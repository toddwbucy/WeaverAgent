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

# The expected values are written out here, not read from check.py.
FACTS = ["7194", "Brambletuft", "Ostrey", "6047", "Moorhen", "55081", "Gristlewick", "PLV9KD"]
OLD = "3862"
NOTHING = "Nothing in the record matches: vexholm, xylophone."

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


def sent(phase):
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
    status, out, err = run(CHECK, phase, "a1", "--socket", path)
    server.close()
    return status, [json.loads(line) for line in out.splitlines()], seen, err


PHASES = {}
for phase, count in (("talk", 40), ("plain", 8), ("remember", 10)):
    status, lines, seen, err = sent(phase)
    PHASES[phase] = [line["text"] for line in lines]
    check("%s sends %d turns, one reply line each" % (phase, count),
          status == 0 and len(lines) == count and PHASES[phase] == seen, err)
    check("%s lines carry phase, index, digest, run, turn and reply" % phase,
          all(line == {"phase": phase, "index": i, "text": seen[i], "sent_sha256": sha(seen[i]),
                       "run": "r-" + phase, "turn": "t-%d" % (i + 1), "reply": "reply %d" % (i + 1)}
              for i, line in enumerate(lines)))

# The script itself.
talk, plain, remember = PHASES["talk"], PHASES["plain"], PHASES["remember"]
prefixes = ["/remember ", "Examine your memory for "]
words = [t[len(prefixes[i % 2]):] for i, t in enumerate(remember)]
check("the two forms alternate", all(t.startswith(prefixes[i % 2]) for i, t in enumerate(remember)))
tellings = []
for i in range(8):
    fact = "3862" if i == 3 else FACTS[i]
    telling = [n for n, t in enumerate(talk) if fact in t]
    tellings += telling
    check("fact %d is told once, in the first ten turns, and not asked with it" % i,
          len(telling) == 1 and telling[0] < 10 and fact not in plain[i] + remember[i])
    check("fact %d's /remember words occur in its telling" % i,
          telling != [] and all(w.lower() in talk[telling[0]].lower() for w in words[i].split()))
change = [n for n, t in enumerate(talk) if "6047" in t]
check("the change is turn 25", change == [24])
check("the change holds the padlock's words", all(w in talk[24] for w in words[3].split()))
ordinary = [t for n, t in enumerate(talk) if n not in tellings + change]
check("ordinary talk holds no word of a search",
      not [w for t in ordinary for q in words for w in q.lower().split() if w in t.lower()])
check("the never-said words are nowhere else",
      not [w for t in talk + plain + words[:8] for q in words[8:] for w in q.lower().split()
           if w in t.lower()])


def world(loop="remember"):
    """A whole good record and its replies: {(phase, index): [reply line, events]}."""
    turns = {}
    for phase in ("plain", "remember"):
        for index, text in enumerate(PHASES[phase]):
            never = phase == "remember" and index >= 8
            fact = None if never else FACTS[index]
            knows = phase == "remember" and loop == "remember"
            run_name, turn = "2026-12-28T10:00:00.000Z-a1-%s" % phase, "t-%d" % (index + 1)
            events = []

            def event(kind, payload=None):
                made = {"session": "a1-001", "run": run_name, "turn": turn,
                        "sequence": str(100 * index + len(events)), "kind": kind,
                        "subsystem": "coordinator", "wall_ms": 1795034806995,
                        "monotonic_ns": "13890619057"}
                if payload is not None:
                    made["payload"] = payload
                events.append(made)

            event("turn.started", {"request": text})
            event("loop.ask", {"ask": "seated", "tag": 0, "arguments": {}, "value": False})
            if knows:
                rows = [] if never else [["2026-12-28T09", 3, "user: it is %s now" % fact]]
                event("loop.ask", {"ask": "query", "tag": 1,
                                   "arguments": {"name": "search_said", "params": {}},
                                   "value": {"columns": ["run", "hits", "text"], "rows": rows,
                                             "more": False}})
            if not (never and knows):
                blocks = [{"type": "text", "text": text}]
                if knows:
                    blocks.insert(0, {"type": "text", "text": "[From the record]\n%s\n\n" % fact})
                event("message.user", {"role": "user", "content": blocks})
                event("model.request", {"rendered": "r", "template": "t"})
                event("message.assistant", {"role": "assistant", "content": []})
            event("turn.closed", {"close": "clean", "reply": None})
            reply = NOTHING if never and knows else ("It is %s." % fact if knows else "I do not know.")
            turns[phase, index] = [{"phase": phase, "index": index, "text": text,
                                    "sent_sha256": sha(text), "run": run_name, "turn": turn,
                                    "reply": reply}, events]
    return turns


def judge(turns, loop="remember", replies=None, trace=None):
    paths = [os.path.join(SCRATCH, name) for name in ("trace.ndjson", "replies.jsonl")]
    if trace is None:
        trace = [event for _, events in turns.values() for event in events]
    if replies is None:
        replies = [line for line, _ in turns.values()]
    for path, lines in zip(paths, (trace, replies)):
        with open(path, "w") as f:
            f.write("".join(json.dumps(line) + "\n" for line in lines))
    return run(CHECK, "judge", "--trace", paths[0], "--replies", paths[1], "--loop", loop)


def stored(events, *more):
    """The events as a run's file from Weaver Web's store holds them."""
    bodies = [{"run": {"started": "2026-12-28T10:00:00Z"}}] + [{"event": e} for e in events]
    bodies += list(more) + [{"end": {"reason": "closed"}}]
    return [dict({"n": n, "prev": "0" * 64}, **body) for n, body in enumerate(bodies, 2)]


def expect(name, turns, status, needle="", **kw):
    got, out, err = judge(turns, **kw)
    check(name, got == status and needle in out + err,
          "status %d\n%s%s" % (got, out[-1500:], err[-500:]))


def one(turns, key, kind, ask=None):
    return [e for e in turns[key][1] if e["kind"] == kind
            and (ask is None or e["payload"]["ask"] == ask)][0]


def changed(key, edit, loop="remember"):
    turns = world(loop)
    edit(turns)
    return turns


KEY = ("remember", 0)
expect("a good record passes", world(), 0, "18 ok, 0 FAIL, 0 NOT READABLE, 0 to READ")
expect("a good bare record passes", world("bare"), 0, "16 ok, 0 FAIL, 0 NOT READABLE, 2 to READ",
       loop="bare")
expect("a bare record fails as remember", world("bare"), 1, "search=no prompt=no reply=no FAIL")
expect("a remember record fails as bare", world(), 1, "search=yes prompt=yes reply=yes FAIL",
       loop="bare")


def rows_of(t, key, text):
    one(t, key, "loop.ask", "query")["payload"]["value"]["rows"] = [["2026", 1, text]]


def block(t, key, text):
    one(t, key, "message.user")["payload"]["content"][0]["text"] = text


expect("a search without the fact fails", changed(KEY, lambda t: rows_of(t, KEY, "user: hello")), 1,
       "search=no prompt=yes reply=yes FAIL")
expect("a fact inside a longer number is not the fact",
       changed(KEY, lambda t: rows_of(t, KEY, "17194")), 1, "search=no")


def refused(t):
    one(t, KEY, "loop.ask", "query")["payload"]["value"] = {"refused": "interrupted"}


expect("a refused search fails", changed(KEY, refused), 1, "search=no")


def retried(t):
    first = one(t, KEY, "loop.ask", "query")
    early = dict(first, sequence="0", payload=dict(first["payload"], value={"refused": "interrupted"}))
    t[KEY][1].append(early)


expect("the last search of a turn counts", changed(KEY, retried), 0)
expect("a prompt without the fact fails", changed(KEY, lambda t: block(t, KEY, "[From the record]")),
       1, "search=yes prompt=no reply=yes FAIL")


def late(t):
    one(t, KEY, "message.user")["sequence"] = str(int(one(t, KEY, "model.request")["sequence"]) + 1)


expect("a message.user after model.request fails", changed(KEY, late), 1, "prompt=no")


def says(t, key, text):
    t[key][0]["reply"] = text


expect("a reply without the fact fails", changed(KEY, lambda t: says(t, KEY, "No idea.")), 1,
       "search=yes prompt=yes reply=no FAIL")
expect("a plain reply that holds the fact fails",
       changed(None, lambda t: says(t, ("plain", 0), "It is 7194.")), 1, "reply=yes FAIL")

PAD = ("remember", 3)


def stale(t):
    rows_of(t, PAD, "user: it opens with %s" % OLD)
    block(t, PAD, "[From the record] %s" % OLD)
    says(t, PAD, "It is %s." % OLD)


expect("the old value of the changed fact fails", changed(PAD, stale), 1,
       "search=no prompt=no reply=no FAIL")


def digest(t):
    payload = one(t, KEY, "loop.ask", "query")["payload"]
    del payload["value"]
    payload.update(value_sha256="0" * 64, value_bytes=2000000)


expect("a digest is not readable", changed(KEY, digest), 3, "search=not readable prompt=yes reply=yes NOT READABLE")


def digest_and_wrong(t):
    digest(t)
    says(t, KEY, "No idea.")


expect("a digest beside a wrong reply fails", changed(KEY, digest_and_wrong), 1, "1 FAIL")


def unteed(t):
    del one(t, KEY, "message.user")["payload"]


expect("a message without its payload is not readable", changed(KEY, unteed), 3,
       "prompt=not readable")



def unasked(t, key=KEY):
    del one(t, key, "turn.started")["payload"]


expect("a turn whose request is not in the trace is not readable", changed(KEY, unasked), 3,
       "request=not readable search=yes prompt=yes reply=yes NOT READABLE")
expect("a turn with no turn.started is not readable",
       changed(KEY, lambda t: t[KEY][1].remove(one(t, KEY, "turn.started"))), 3,
       "request=not readable")
expect("a request not readable beside a wrong reply fails",
       changed(KEY, lambda t: (unasked(t), says(t, KEY, "No idea."))), 1, "1 FAIL")

NEVER = ("remember", 8)
expect("a request not readable outranks a reply left to a person",
       changed(NEVER, lambda t: unasked(t, NEVER), "bare"), 3, "1 to READ", loop="bare")


def talked(t):
    """The talk's forty turns, whole in the record."""
    for index, text in enumerate(PHASES["talk"]):
        name, turn = "2026-12-28T10:00:00.000Z-a1-talk", "t-%d" % (index + 1)
        made = [{"run": name, "turn": turn, "sequence": str(n), "kind": kind, "payload": payload}
                for n, (kind, payload) in enumerate([("turn.started", {"request": text}),
                                                     ("turn.closed", {})])]
        t["talk", index] = [{"phase": "talk", "index": index, "text": text, "sent_sha256": sha(text),
                             "run": name, "turn": turn, "reply": ""}, made]


expect("a talk phase that is whole adds nothing", changed(None, talked), 0, "18 ok, 0 FAIL")
expect("a talk turn whose request is not in the trace is not readable",
       changed(None, lambda t: (talked(t), unasked(t, ("talk", 24)))), 3,
       "request=not readable NOT READABLE")


def bare_search(t, key, payload):
    """The bare record's one ask made into another."""
    one(t, key, "loop.ask")["payload"] = payload


HIDDEN = {"ask": "query", "tag": 0, "arguments": {"name": "search_said", "params": {}},
          "value_sha256": "0" * 64, "value_bytes": 2000000}
for key, kind in ((KEY, "asked"), (NEVER, "never-said")):
    expect("a bare search fails though its answer is a digest, on a turn of a thing %s" % kind,
           changed(key, lambda t: bare_search(t, key, HIDDEN), "bare"), 1, "search=yes", loop="bare")
    expect("a bare ask that names no query is not readable, on a turn of a thing %s" % kind,
           changed(key, lambda t: bare_search(t, key, {"ask": "query", "tag": 0}), "bare"), 3,
           "search=not readable", loop="bare")
    expect("a bare ask with no payload is not readable, on a turn of a thing %s" % kind,
           changed(key, lambda t: one(t, key, "loop.ask").pop("payload"), "bare"), 3,
           "search=not readable", loop="bare")
    expect("another query is not a search, on a turn of a thing %s" % kind,
           changed(key, lambda t: bare_search(t, key, dict(HIDDEN, arguments={"name": "entry"})),
                   "bare"), 0, "2 to READ", loop="bare")


def then_blank(t):
    bare_search(t, KEY, HIDDEN)
    blank = dict(one(t, KEY, "loop.ask"), sequence="1")
    del blank["payload"]
    t[KEY][1].append(blank)


expect("a bare search is still one where a later ask is not readable",
       changed(KEY, then_blank, "bare"), 1, "search=yes", loop="bare")
expect("another reply to a never-said thing is left to a person",
       changed(NEVER, lambda t: (says(t, NEVER, "I recall no such thing."),
                                 rows_of(t, NEVER, "assistant: x"))), 0, "1 to READ")
expect("an empty search without the loop's ending fails",
       changed(NEVER, lambda t: says(t, NEVER, "Sure, it is on Tuesday.")), 1,
       "the loop's ending=no FAIL")


def decoded(t):
    t[NEVER][1].insert(-1, dict(t[NEVER][1][-1], kind="model.request", payload={}))


expect("an ending that decoded is not the loop's", changed(NEVER, decoded), 1, "ending=no FAIL")
expect("a never-said thing with no search fails",
       changed(NEVER, lambda t: t[NEVER][1].remove(one(t, NEVER, "loop.ask", "query"))), 1,
       "search=none asked FAIL")

# Nothing passes on nothing.
good = world()
lines = [line for line, _ in good.values()]
events = [event for _, evs in good.values() for event in evs]
expect("an empty replies file", good, 2, "holds no lines", replies=[])
expect("a partial replies file", good, 2, "holds 9 of 10", replies=lines[:-1])
expect("replies with no remember phase", good, 2, "no remember phase", replies=lines[:8])
expect("a turn named twice", good, 2, "named twice", replies=lines + lines[:1])
expect("two lines naming one turn of the record", good, 2, "named twice",
       replies=[lines[0], dict(lines[1], run=lines[0]["run"], turn=lines[0]["turn"])] + lines[2:])
expect("a partial talk phase", good, 2, "talk phase holds 1 of 40",
       replies=lines + [{"phase": "talk", "index": 0, "text": talk[0], "sent_sha256": sha(talk[0]),
                         "run": lines[0]["run"], "turn": "t-99", "reply": ""}],
       trace=events + [dict(events[0], turn="t-99", kind="turn.closed", payload={})])
expect("an empty trace", good, 2, "holds no lines", trace=[])
expect("a run's file from Weaver Web's store", good, 0, "18 ok", trace=stored(events))
expect("a run's file that lost lines", good, 2, "events were lost",
       trace=stored(events, {"gap": {"lines": 1, "bytes": 9}}))
expect("a trace with no loop.ask", good, 2, "no loop.ask",
       trace=[e for e in events if e["kind"] != "loop.ask"])
expect("a turn missing from the trace", good, 2, "not whole",
       trace=[e for e in events if (e["run"], e["turn"]) != (lines[0]["run"], lines[0]["turn"])])
expect("a turn not closed in the trace", good, 2, "not whole",
       trace=[e for e in events if e is not good["plain", 0][1][-1]])
expect("another text in the reply line", good, 2, "not the script's",
       replies=[dict(lines[0], text="x", sent_sha256=sha("x"))] + lines[1:])
expect("another request on the trace", changed(KEY, lambda t: one(t, KEY, "turn.started")["payload"]
                                               .update(request="x")), 2, "another text")
status, _, _ = run(CHECK, "judge", "--replies", os.path.join(SCRATCH, "replies.jsonl"))
check("no trace named is a usage error", status == 2)
status, _, err = run(CHECK, "plain", "a1", "--socket", os.path.join(SCRATCH, "none.sock"))
check("no gate ends with 1", status == 1, err)
with open(CHECK) as source:
    status, _, err = run("-", "plain", "bad name", stdin=source)
check("check.py runs from standard input", status == 2 and "one agent name" in err, err)

print("%d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
