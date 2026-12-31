"""test_check: check.py run as it is invoked, against built trace lines, built save
points and a stub gate. Standard library only. Run as python3 -I -B test_check.py;
exits 1 on a failure."""
import atexit
import copy
import hashlib
import json
import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK = os.path.join(HERE, "check.py")
SCRATCH = tempfile.mkdtemp(prefix="test-lines.")
atexit.register(shutil.rmtree, SCRATCH, True)

failed = []
passed = 0


def check(name, ok, detail=""):
    global passed
    if ok:
        passed += 1
    else:
        failed.append(name)
        print("FAIL " + name + ("\n" + detail if detail else ""))


def run(*args, stdin=None):
    done = subprocess.run([sys.executable, "-I", "-B"] + list(args), capture_output=True,
                          text=True, timeout=60, stdin=stdin)
    return done.returncode, done.stdout, done.stderr


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


# The expected values are written out here, not read from check.py.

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


RUNS = {"lines": "2026-12-20T09:00:00.000Z-a1-one",
        "again": "2026-12-21T09:00:00.000Z-a1-two",
        "lost": "2026-12-22T09:00:00.000Z-a1-three",
        "after": "2026-12-23T09:00:00.000Z-a1-four"}
# The day of every write, which is not the day any run's name holds.
DAY = "2026-12-19"
AT = DAY + "T23:59:59Z"
# The same instant, as an event's own time.
WALL_MS = 1797724799000

N1 = "The locker code is 7194."
N1B = "The locker code is 7195."
N2 = "the ferry leaves from pier 3, keep it?"
N2B = "the ferry leaves from pier 4"
N3 = "The kiln rota:\nMonday is Ostrey.\nFriday is nobody."
N4 = "Orchard ledger: " + "quince " * 300 + "done."
N5 = "A passing thought about the teapot."
N6 = "The teapot lid is blue."
JARS = {n: "Shelf label %d reads plum." % n for n in range(7, 20)}
N20 = "The spare key is under the third flowerpot."


def q(query, **params):
    return ("query", query, dict(params, caller="operator"))


def read_note(number):
    return q("note", number=number)


def read_thing(place, name):
    return q("working_thing", place=place, name=name)


def read_notes(before=1000000000, most=15):
    return q("notes", before=before, most=most)


def search(*words):
    return q("search_notes", words=list(words), most=6)


def change(name, values, value=None):
    return ("change", name, values, value or {"landed": True})


def cols(place, name, value=None, amount=None):
    return {"place": place, "name": name, "value": value, "amount": amount}


def says(line, reply, *asks, write=None):
    return {"line": line, "reply": reply, "asks": list(asks), "write": write}


def unknown(line):
    return says(line, forms(line))


def added(line, number, text):
    return says(line, "Note %d is added: %s" % (number, text),
                change("add_note", {"note": text}), read_notes(most=1), read_note(number),
                write=("state.append", "notes", "add_note", {"note": text}, number))


def changed(line, number, old, new):
    values = {"id": number, "note": new}
    return says(line, "Note %d is changed.\nBefore: %s\nNow: %s" % (number, old, new),
                read_note(number), change("change_note", values), read_note(number),
                write=("state.change", "notes", "change_note", values, number))


def removed(line, number, old):
    return says(line, "Note %d is removed. It said: %s" % (number, old), read_note(number),
                change("remove_note", {"id": number}),
                write=("state.remove", "notes", "remove_note", {"id": number}, number))


def no_note(line, number):
    return says(line, "There is no note %d. Nothing was changed. To see them all: /find "
                "notes" % number, read_note(number))


def held(line, reply, values):
    place, name = values["place"], values["name"]
    return says(line, reply, change("add_working", values), read_thing(place, name),
                write=("state.append", "working", "add_working", values, (place, name)))


def rewritten(line, reply, values):
    place, name = values["place"], values["name"]
    return says(line, reply, read_thing(place, name), change("change_working", values),
                read_thing(place, name),
                write=("state.change", "working", "change_working", values, (place, name)))


def lines_of(*rows):
    return "\n".join(rows)


def row(number, text):
    return "%4d  %s  %s" % (number, DAY, text)


def note(number, text):
    return "Note %d  %s\n%s" % (number, DAY, text)


FOUR = lines_of("4 notes, the newest first.", row(4, N4[:200] + " [cut]"),
                row(3, "The kiln rota: Monday is Ostrey. Friday is nobody."), row(2, N2),
                row(1, N1), "To read one whole: /find note 4")
ALL = lines_of("Showing 15 of 17 notes, the newest first.",
               *[row(n, JARS[n]) for n in range(19, 6, -1)], row(6, N6),
               row(4, N4[:200] + " [cut]"), "To read one whole: /find note 19",
               "For older ones: /find notes before 4")
OLD = lines_of("Showing 3 of 17 notes, the newest first.", row(4, N4[:200] + " [cut]"),
               row(2, N2B), row(1, N1B), "To read one whole: /find note 4")
QUINCE = "Notes that hold: quince.\n\n" + note(4, N4[:2000] + " [cut]")
SHELF = "\n\n".join(["Notes that hold: shelf, label."]
                    + [note(n, JARS[n]) for n in range(19, 13, -1)])
INVENTORY = "inventory holds:\ncoin: 0\nlamp: 1, dented brass\nmap: torn at the fold"
IN_INVENTORY = ("query", "working_in", {"place": "inventory", "most": 51})

FINDS = [
    says("/find notes", ALL, read_notes()),
    says("/find notes before 6", OLD, read_notes(6)),
    says("/find notes before 1", "There is no note before 1.", read_notes(1)),
    says("/find notes shelf label", SHELF, search("shelf", "label")),
    says("/find notes quince", QUINCE, search("quince")),
    says("/find notes vexholm", "No note holds: vexholm.", search("vexholm")),
    says("/find note 1", note(1, N1B), read_note(1)),
    says("/find note 3", "There is no note 3. To see them all: /find notes", read_note(3)),
    says("/find working", "Places in the working data:\ninventory: 3 things\nshed: 1 thing",
         q("working_places", most=51)),
    says("/find working inventory", INVENTORY, IN_INVENTORY),
    says("/find working shed", "shed holds:\noar: ash wood, two of them.",
         ("query", "working_in", {"place": "shed", "most": 51})),
    says("/find working cellar", "There is nothing in cellar. To see the places: /find "
         "working", ("query", "working_in", {"place": "cellar", "most": 51})),
]

NO_ROPE = ("There is no rope in inventory. Nothing was changed. To see the place: /find "
           "working inventory")

SCRIPT = {
    "lines": [
        says("/find notes", "There are no notes yet. To add one: /add note The locker code "
             "is 7194.", read_notes()),
        says("/find working", "Nothing is in the working data yet. To add something: /add "
             "working inventory, lamp, 2, brass", q("working_places", most=51)),
        added("/add note " + N1, 1, N1),
        added("/ADD Note: " + N2, 2, N2),
        added("/add note " + N3, 3, N3),
        added("/add note " + N4, 4, N4),
        says("/find notes", FOUR, read_notes()),
        says("/find notes ferry locker?",
             "Notes that hold: locker, ferry.\n\n%s\n\n%s" % (note(2, N2), note(1, N1)),
             search("locker", "ferry")),
        says("/find notes quince", QUINCE, search("quince")),
        says("/find notes vexholm", "No note holds: vexholm.", search("vexholm")),
        says("/find note 1", note(1, N1), read_note(1)),
        changed("/change note 1 " + N1B, 1, N1, N1B),
        changed("/change note 2: " + N2B, 2, N2, N2B),
        says("/find note 1.", note(1, N1B), read_note(1)),
        removed("/remove note 3", 3, N3),
        says("/find note 3", "There is no note 3. To see them all: /find notes",
             read_note(3)),
        no_note("/remove note 3", 3),
        no_note("/change note 3 The kiln is cold.", 3),
        added("/add note " + N5, 5, N5),
        removed("/remove note 5.", 5, N5),
        added("/add note " + N6, 6, N6),
    ] + [added("/add note " + JARS[n], n, JARS[n]) for n in range(7, 20)] + [
        held("/add working inventory, lamp, 2, brass",
             "inventory now holds lamp: 2, brass.", cols("inventory", "lamp", "brass", 2)),
        held("/add working inventory, map", "inventory now holds map.",
             cols("inventory", "map")),
        held("/add working inventory, rope, 40", "inventory now holds rope: 40.",
             cols("inventory", "rope", amount=40)),
        held("/add working shed, oar, ash wood, two of them.",
             "shed now holds oar: ash wood, two of them.",
             cols("shed", "oar", "ash wood, two of them.")),
        held("/add working inventory., coin?, 0", "inventory now holds coin: 0.",
             cols("inventory", "coin", amount=0)),
        says("/add working inventory, lamp, 9, tin",
             "inventory holds lamp already: 2, brass. Nothing was changed. To change it: "
             "/change working inventory, lamp, ...",
             change("add_working", cols("inventory", "lamp", "tin", 9),
                    {"refused": "row-stands"}), read_thing("inventory", "lamp")),
        rewritten("/change working inventory, lamp, 3",
                  "lamp in inventory is changed.\nBefore: 2, brass\nNow: 3, brass",
                  cols("inventory", "lamp", "brass", 3)),
        rewritten("/change working inventory, map, torn at the fold",
                  "map in inventory is changed.\nBefore: (nothing more)\nNow: torn at the "
                  "fold", cols("inventory", "map", "torn at the fold")),
        rewritten("/change working inventory, lamp, 1, dented brass",
                  "lamp in inventory is changed.\nBefore: 3, brass\nNow: 1, dented brass",
                  cols("inventory", "lamp", "dented brass", 1)),
        says("/remove working inventory, rope.",
             "rope is taken out of inventory. It was: 40.", read_thing("inventory", "rope"),
             change("remove_working", {"place": "inventory", "name": "rope"}),
             write=("state.remove", "working", "remove_working",
                    {"place": "inventory", "name": "rope"}, ("inventory", "rope"))),
        says("/remove working inventory, rope", NO_ROPE, read_thing("inventory", "rope")),
        says("/change working inventory, rope, 5", NO_ROPE,
             read_thing("inventory", "rope")),
        says("/add working %s, lamp" % ("p" * 201),
             "A place and a name are at most 200 characters each."),
    ] + [unknown(line) for line in (
        "/find", "/find locker", "/find conversation", "/find conversations what is it",
        "/find note", "/find note seven", "/find note 1234567890", "/find notes what is it",
        "/add", "/add note", "/add the locker code", "/add notes about the kiln",
        "/add working", "/add working inventory", "/add working , lamp",
        "/add working inventory, ?!", "/change", "/change the locker code",
        "/change note 1", "/change note 1,7196", "/change note one 7196",
        "/change working inventory, lamp", "/remove", "/remove conversation 1",
        "/remove note", "/remove note 1 2", "/remove working inventory",
        "/remove working inventory, lamp, 2")] + FINDS,
    "again": FINDS,
    "lost": [added("/add note " + N20, 20, N20)],
    "after": [
        says("/find notes", ALL, read_notes()),
        says("/find note 20", "There is no note 20. To see them all: /find notes",
             read_note(20)),
        says("/find notes flowerpot", "No note holds: flowerpot.", search("flowerpot")),
        says("/find working inventory", INVENTORY, IN_INVENTORY),
    ],
}


# What is sent.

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


for phase, steps in SCRIPT.items():
    status, got, seen, err = sent(phase)
    want = [step["line"] for step in steps]
    check("%s sends its lines" % phase, status == 0 and seen == want, err + repr(seen))
    check("%s prints one reply line each" % phase, got == [
        {"phase": phase, "index": i, "text": text, "sent_sha256": sha(text),
         "run": "r-" + phase, "turn": "t-%d" % (i + 1), "reply": "reply %d" % (i + 1)}
        for i, text in enumerate(want)])


# A good record and good save points.

def world():
    """{"turns": {(phase, index): [reply line, events]}, "before": tables, "after":
    tables}."""
    turns, tables, saved = {}, {"notes": {}, "working": {}}, None
    for phase, steps in SCRIPT.items():
        if phase == "lost":
            saved = copy.deepcopy(tables)
        for index, step in enumerate(steps):
            run_name, turn = RUNS[phase], "t-%d" % (index + 1)
            events = []

            def event(kind, payload):
                events.append({"session": "a1-001", "run": run_name, "turn": turn,
                               "sequence": str(1000 * index + len(events) + 1),
                               "kind": kind, "subsystem": "coordinator", "wall_ms": WALL_MS,
                               "payload": payload})
                return 1000 * index + len(events)

            event("turn.started", {"request": step["line"]})
            for one_ask in step["asks"]:
                payload = {"ask": "query", "tag": len(events), "value": None}
                if one_ask[0] == "query":
                    params = dict(one_ask[2])
                    if "words" in params:
                        params["words"] = json.dumps(params["words"])
                    payload["arguments"] = {"name": one_ask[1], "params": params}
                    event("loop.ask", payload)
                    continue
                _, name, values, value = one_ask
                payload.update(ask="change_state", value=value,
                               arguments={"name": name, "values": values})
                if step["write"] is not None:
                    kind, table, write, stands, key = step["write"]
                    rows = tables[table]
                    full = dict(stands)
                    if kind != "state.remove":
                        full.update(turn="%s/%s" % (run_name, turn), at=AT,
                                    origin="external")
                    record = {"table": table, "values": full, "origin": "external",
                              "append" if kind == "state.append" else "write": write}
                    if kind != "state.append":
                        record["before"] = {k: v for k, v in rows[key].items()
                                            if v is not None}
                    sequence = event(kind, record)
                    payload["written"] = {"run": run_name, "sequence": sequence}
                    if kind == "state.remove":
                        del rows[key]
                    else:
                        rows[key] = dict(full, id=key) if table == "notes" else full
                event("loop.ask", payload)
            event("turn.closed", {"close": "clean", "reply_text": step["reply"]})
            turns[phase, index] = [{"phase": phase, "index": index, "text": step["line"],
                                    "sent_sha256": sha(step["line"]), "run": run_name,
                                    "turn": turn, "reply": step["reply"]}, events]
        if phase == "lost":
            tables = copy.deepcopy(saved)
    return {"turns": turns, "before": saved, "after": copy.deepcopy(tables)}


COLUMNS = {"notes": ("id", "note", "turn", "at", "origin"),
           "working": ("place", "name", "value", "amount", "turn", "at", "origin")}


def save_point(name, tables):
    path = os.path.join(SCRATCH, name)
    if os.path.exists(path):
        os.remove(path)
    store = sqlite3.connect(path)
    for table, columns in COLUMNS.items():
        store.execute("CREATE TABLE %s (%s)" % (table, ", ".join(columns)))
        rows = tables[table].values() if isinstance(tables[table], dict) else tables[table]
        for one_row in rows:
            store.execute("INSERT INTO %s VALUES (%s)" % (table, ", ".join("?" * len(columns))),
                          [one_row.get(column) for column in columns])
    store.commit()
    image = store.serialize()
    store.close()
    write_save_point(path, image)
    return path


def write_save_point(path, image, version=2, length=None, summed=None):
    """The three parts of a save point's file, as the member writes them. That the real
    one reads is held by a test of weaver-state, which writes one and has it read."""
    stamp = json.dumps({"weaver-save-point": version, "run": "r", "sequence": 1, "turn": 1,
                        "schema": "0" * 64, "schema-file": "0" * 64,
                        "image": len(image) if length is None else length,
                        "taken": {"pid": 1, "ordinal": 0, "wall_ns": "1"}},
                       separators=(",", ":")).encode()
    summed = hashlib.sha256(stamp + b"\n" + (summed or image)).hexdigest()
    with open(path, "wb") as f:
        f.write(stamp + b"\n" + json.dumps({"check": summed}).encode() + b"\n" + image)


def judge(made, replies=None, trace=None, stores=("before", "after")):
    paths = [os.path.join(SCRATCH, name) for name in ("trace.ndjson", "replies.jsonl")]
    if trace is None:
        trace = [event for _, events in made["turns"].values() for event in events]
    if replies is None:
        replies = [line for line, _ in made["turns"].values()]
    for path, lines in zip(paths, (trace, replies)):
        with open(path, "w") as f:
            f.write("".join(json.dumps(line) + "\n" for line in lines))
    args = [CHECK, "judge", "--trace", paths[0], "--replies", paths[1]]
    for name in stores:
        args += ["--store", save_point(name + ".db", made[name])]
    return run(*args)


def expect(name, made, status, needle="", **kw):
    got, out, err = judge(made, **kw)
    check(name, got == status and needle in out + err,
          "status %d\n%s%s" % (got, out[-1500:], err[-500:]))


def fails(name, made, key, *wrong, **kw):
    """The turn at key fails on exactly the checks named, and no other turn fails."""
    got, out, err = judge(made, **kw)
    bad = [line for line in out.splitlines() if line.endswith(" FAIL")]
    start = "%s %d " % key
    turn = [line for line in bad if line.startswith(start)]
    named = [word.split("=")[0] for word in turn[0].split(": ")[-1].split()
             if word.endswith("=no")] if turn else []
    others = [line for line in bad if line.split()[0] in SCRIPT and line not in turn]
    check(name, got == 1 and len(turn) == 1 and named == list(wrong) and not others,
          "status %d\n%s%s" % (got, "\n".join(line[:200] for line in bad[:5]), err[-500:]))


GOOD = world()


def broken(edit):
    made = copy.deepcopy(GOOD)
    edit(made)
    return made


def at(line, phase="lines", nth=0):
    """The key of the nth turn of a phase that sent line."""
    return phase, [i for i, step in enumerate(SCRIPT[phase]) if step["line"] == line][nth]


def event(made, key, kind, nth=-1):
    return [e for e in made["turns"][key][1] if e["kind"] == kind][nth]


def replied(key, reply):
    """The turn answers reply, on the wire and in the record alike."""
    def edit(made):
        made["turns"][key][0]["reply"] = reply
        event(made, key, "turn.closed")["payload"]["reply_text"] = reply
    return broken(edit)


TOTAL = sum(len(steps) for steps in SCRIPT.values()) + 3
got, out, err = judge(GOOD)
check("a good run passes", got == 0 and "%d ok, 0 FAIL, 0 NOT READABLE" % TOTAL in out,
      "status %d\n%s%s" % (got, out[-3000:], err[-500:]))
check("a good run says the known limit", "lost: note 20 is in the record and is not in the "
      "store after the crash. This is the known limit" in out, out[-1000:])


def another_day(made):
    for _, turn_events in made["turns"].values():
        for one_event in turn_events:
            one_event["wall_ms"] -= 86400000


expect("the day is the write's and not the event's", broken(another_day), 0)

# Each reply, broken.
for phase, steps in SCRIPT.items():
    for index, step in enumerate(steps):
        made = replied((phase, index), "x" + step["reply"])
        got, out, err = judge(made, stores=())
        start = "%s %d " % (phase, index)
        line = [one for one in out.splitlines() if one.startswith(start)]
        check("a wrong reply to %s %d fails" % (phase, index),
              got == 1 and len(line) == 1 and "reply=no asks=yes quiet=yes record=yes "
              "closed=yes FAIL" in line[0], out[-500:] + err[-500:])

FIRST = at("/find notes", nth=1)
END = at("/find notes", nth=2)
for name, key, reply in (
        ("a list in the wrong order", FIRST, FOUR.replace(row(2, N2) + "\n" + row(1, N1),
                                                         row(1, N1) + "\n" + row(2, N2))),
        ("a list with the run's day", FIRST, FOUR.replace(DAY, "2026-12-20")),
        ("a list with a note not cut", FIRST, FOUR.replace(" [cut]", "")),
        ("a list with another count", END, ALL.replace("of 17", "of 19")),
        ("a list with no older line", END, ALL.split("\nFor older")[0]),
        ("a search cut nowhere", at("/find notes quince"), QUINCE.replace(" [cut]", "")),
        ("a note given again", at("/add note " + N6), "Note 5 is added: " + N6),
        ("a change with Before and Now swapped", at("/change note 1 " + N1B),
         "Note 1 is changed.\nBefore: %s\nNow: %s" % (N1B, N1)),
        ("a refused add told as added", at("/add working inventory, lamp, 9, tin"),
         "inventory now holds lamp: 9, tin."),
        ("a second full stop", at("/add working shed, oar, ash wood, two of them."),
         "shed now holds oar: ash wood, two of them.."),
        ("the old list of forms", at("/find"), "/find takes one of these:")):
    fails(name + " fails", replied(key, reply), key, "reply")


# The asks, broken.

def ask_of(made, key, nth):
    return event(made, key, "loop.ask", nth)["payload"]


def add(key, kind, payload):
    def edit(made):
        events = made["turns"][key][1]
        events.insert(-1, dict(events[-1], kind=kind, payload=payload,
                               sequence=events[-1]["sequence"]))
    return broken(edit)


for name, ask in (("a decode", "decode"), ("a flush", "flush"), ("a recall", "recall")):
    fails("%s ask fails" % name, add(FIRST, "loop.ask", {"ask": ask, "arguments": {}}), FIRST,
          "asks")
fails("a query where none is due fails",
      add(at("/find"), "loop.ask", {"ask": "query",
                                   "arguments": {"name": "notes", "params": {}}}),
      at("/find"), "asks")
CHANGE = at("/change note 1 " + N1B)
fails("a note not read back fails",
      broken(lambda m: m["turns"][CHANGE][1].remove(event(m, CHANGE, "loop.ask"))),
      CHANGE, "asks")


def param(key, nth, name, value):
    def edit(made):
        ask_of(made, key, nth)["arguments"]["params"][name] = value
    return broken(edit)


for name, key, made in (
        ("a list of 20", FIRST, param(FIRST, 0, "most", 20)),
        ("a list bounded at 1000", FIRST, param(FIRST, 0, "before", 1000)),
        ("a caller that is the agent", FIRST, param(FIRST, 0, "caller", "agent")),
        ("words in the order typed", at("/find notes ferry locker?"),
         param(at("/find notes ferry locker?"), 0, "words", '["ferry", "locker"]')),
        ("another note read", CHANGE, param(CHANGE, 0, "number", 2))):
    fails(name + " fails", made, key, "asks")

LAMP = at("/change working inventory, lamp, 3")
fails("the column left out sent as null fails",
      broken(lambda m: ask_of(m, LAMP, 1)["arguments"]["values"].update(value=None)),
      LAMP, "asks")
STANDS = at("/add working inventory, lamp, 9, tin")
fails("a refusal answered as landed fails",
      broken(lambda m: ask_of(m, STANDS, 0).update(value={"landed": True})), STANDS, "asks")

for kind in ("model.request", "model.output", "message.user", "state.write"):
    fails("a %s on a turn fails" % kind, add(FIRST, kind, {}), FIRST, "quiet")

# The record, broken.
ADD = at("/add note " + N1)
REMOVE = at("/remove note 3")
ROPE = at("/remove working inventory, rope.")
WRITES = ((ADD, "state.append"), (CHANGE, "state.change"), (REMOVE, "state.remove"),
          (LAMP, "state.change"), (ROPE, "state.remove"))


def payload_edit(key, kind, edit):
    return broken(lambda m: edit(event(m, key, kind)["payload"]))


for key, kind in WRITES:
    for name, edit in (
            ("in another table", lambda p: p.update(table="entries")),
            ("of another origin", lambda p: p.update(origin="model")),
            ("with another value",
             lambda p: p["values"].update({next(iter(p["values"])): "x"})),
            ("with a value more", lambda p: p["values"].update(extra="x"))):
        fails("a %s %s fails" % (kind, name), payload_edit(key, kind, edit), key, "record")
    fails("a %s left out fails" % kind,
          broken(lambda m: m["turns"][key][1].remove(event(m, key, kind))), key, "record")
    fails("a %s twice fails" % kind,
          add(key, kind, event(GOOD, key, kind)["payload"]), key, "record")
    other = "state.append" if kind != "state.append" else "state.change"
    fails("a %s under another kind fails" % kind,
          broken(lambda m: event(m, key, kind).update(kind=other)), key, "record")
for key, kind in ((CHANGE, "state.change"), (REMOVE, "state.remove"),
                  (LAMP, "state.change"), (ROPE, "state.remove")):
    for name, edit in (
            ("with no old row", lambda p: p.pop("before")),
            ("with another old row",
             lambda p: p["before"].update({next(iter(p["before"])): "x"}))):
        fails("a %s %s fails" % (kind, name), payload_edit(key, kind, edit), key, "record")
    fails("a %s naming another write fails" % kind,
          payload_edit(key, kind, lambda p: p.update(write="x")), key, "record")
fails("an append with an old row fails",
      payload_edit(ADD, "state.append", lambda p: p.update(before={})), ADD, "record")
fails("an append naming another append fails",
      payload_edit(ADD, "state.append", lambda p: p.update(append="x")), ADD, "record")
for name, edit in (
        ("no turn", lambda p: p["values"].pop("turn")),
        ("no time", lambda p: p["values"].pop("at")),
        ("the model's origin in its row", lambda p: p["values"].update(origin="model"))):
    got, out, err = judge(payload_edit(ADD, "state.append", edit), stores=())
    start = "%s %d " % ADD
    line = [one for one in out.splitlines() if one.startswith(start)]
    check("a record with %s fails" % name, got == 1 and "record=no" in line[0], out[-500:])


def late(made):
    events = made["turns"][ADD][1]
    record = event(made, ADD, "state.append")
    record["sequence"] = str(int(events[-1]["sequence"]) + 1)
    ask_of(made, ADD, 0)["written"]["sequence"] = int(record["sequence"])


# The record's sequence is past its ask's.
fails("a record after its ask fails", broken(late), ADD, "record")
for name, edit in (
        ("no written", lambda p: p.pop("written")),
        ("a written of another sequence", lambda p: p["written"].update(sequence=1)),
        ("a written of another run", lambda p: p["written"].update(run=RUNS["again"])),
        ("a written with a landed", lambda p: p["written"].update(landed=1))):
    fails(name + " fails", broken(lambda m: edit(ask_of(m, ADD, 0))), ADD, "record")
fails("a written on a query fails",
      broken(lambda m: ask_of(m, ADD, 1).update(written={"run": RUNS["lines"],
                                                        "sequence": 1})), ADD, "record")
fails("a record where the write was refused fails",
      add(STANDS, "state.append", event(GOOD, at("/add working inventory, map"),
                                        "state.append")["payload"]), STANDS, "record")
NONE = at("/change note 3 The kiln is cold.")
fails("a record where no row is named fails",
      add(NONE, "state.change", event(GOOD, CHANGE, "state.change")["payload"]), NONE,
      "record")

# The close, broken.
for name, edit in (
        ("a stopped close", lambda p: p.update(close="stopped")),
        ("another reply_text", lambda p: p.update(reply_text="x")),
        ("no reply_text", lambda p: p.pop("reply_text"))):
    fails(name + " fails", payload_edit(FIRST, "turn.closed", edit), FIRST, "closed")


# Not readable.
def dropped(key, kind, nth=-1):
    return broken(lambda m: event(m, key, kind, nth).pop("payload"))


expect("a close with no payload is not readable", dropped(FIRST, "turn.closed"), 3,
       "closed=not readable")
expect("an ask with no payload is not readable", dropped(FIRST, "loop.ask"), 3,
       "asks=not readable")
expect("a record with no payload is not readable", dropped(ADD, "state.append"), 3,
       "record=not readable")


def digest(made):
    payload = ask_of(made, CHANGE, 1)
    del payload["arguments"]
    payload["arguments_sha256"] = "0" * 64


expect("an ask that keeps only a digest is not readable", broken(digest), 3,
       "asks=not readable")
expect("a turn whose request is not in the trace is not readable",
       dropped(FIRST, "turn.started"), 3, "request=not readable")


# The next load.
def next_load(made):
    key = ("again", 0)
    made["turns"][key][0]["reply"] = ALL + "x"
    event(made, key, "turn.closed")["payload"]["reply_text"] = ALL + "x"


expect("a next load that answers otherwise fails", broken(next_load), 1,
       "as the first did: same=no FAIL")


# The save points.
def rows(name, table, edit):
    return broken(lambda m: edit(m[name][table]))


for store in ("before", "after"):
    needle = "%s.db: " % store
    for name, table, edit in (
            ("a note missing", "notes", lambda t: t.pop(1)),
            ("a note more", "notes",
             lambda t: t.update({99: {"id": 99, "note": "x", "origin": "external"}})),
            ("a removed note still there", "notes",
             lambda t: t.update({3: {"id": 3, "note": N3, "origin": "external"}})),
            ("an old text", "notes", lambda t: t[1].update(note=N1)),
            ("a note of another origin", "notes", lambda t: t[1].update(origin="operator")),
            ("a note of another turn", "notes", lambda t: t[1].update(turn="x")),
            ("another amount", "working",
             lambda t: t["inventory", "lamp"].update(amount=3)),
            ("a value lost", "working", lambda t: t["inventory", "map"].update(value=None)),
            ("a thing still there", "working",
             lambda t: t.update({("inventory", "rope"): {"place": "inventory",
                                                         "name": "rope", "amount": 40}})),
            ("a thing of another origin", "working",
             lambda t: t["shed", "oar"].update(origin="model"))):
        got, out, err = judge(rows(store, table, edit))
        line = [one for one in out.splitlines() if needle in one]
        check("%s in the save point %s fails" % (name, store),
              got == 1 and len(line) == 1 and "%s=no" % table in line[0]
              and "1 FAIL" in out, out[-800:] + err[-500:])

LOST_ROW = {"id": 20, "note": N20, "turn": RUNS["lost"] + "/t-1", "at": AT,
            "origin": "external"}
for store in ("before", "after"):
    expect("the lost note in the save point %s fails" % store,
           rows(store, "notes", lambda t: t.update({20: dict(LOST_ROW)})), 1,
           "the lost note stands in")
    got, out, err = judge(rows(store, "notes", lambda t: t.update({20: dict(LOST_ROW)})))
    check("a held lost note is not called the known limit (%s)" % store,
          "known limit" not in out, out[-800:])
LOST = ("lost", 0)
no_record = broken(lambda m: m["turns"][LOST][1].remove(event(m, LOST, "state.append")))
fails("a lost note that the record does not hold fails", no_record, LOST, "record")
got, out, err = judge(no_record)
check("an unrecorded lost note is not called the known limit", "known limit" not in out,
      out[-800:])

got, out, err = judge(GOOD, stores=())
check("no save point is said", got == 0 and "no --store: the tables were not judged" in out
      and "was not looked for in a save point taken after the crash" in out,
      out[-800:] + err)
got, out, err = judge(GOOD, stores=("before",))
check("one save point is judged", got == 0 and "before.db: notes=yes working=yes ok" in out
      and "was not looked for" in out, out[-800:] + err)

path = save_point("kept.db", GOOD["after"])
with open(path, "rb") as f:
    was = f.read()
names = sorted(os.listdir(SCRATCH))
judge(GOOD)
run(CHECK, "judge", "--trace", os.path.join(SCRATCH, "trace.ndjson"), "--replies",
    os.path.join(SCRATCH, "replies.jsonl"), "--store", path)
with open(path, "rb") as f:
    check("a save point is not written", f.read() == was)
check("no file is made beside a save point", sorted(os.listdir(SCRATCH)) == names,
      repr(set(os.listdir(SCRATCH)) - set(names)))

judge(GOOD)
BASE = ["judge", "--trace", os.path.join(SCRATCH, "trace.ndjson"), "--replies",
        os.path.join(SCRATCH, "replies.jsonl")]
missing = os.path.join(SCRATCH, "none.db")
status, _, err = run(CHECK, *BASE, "--store", missing)
check("a save point that is not there is an input error",
      status == 2 and "cannot read the save point" in err and not os.path.exists(missing), err)

# A file that is no whole save point of this version is refused, never judged.
with open(save_point("whole.db", GOOD["after"]), "rb") as f:
    IMAGE = f.read().split(b"\n", 2)[2]
torn = os.path.join(SCRATCH, "torn.db")


def bare(path):
    with open(path, "wb") as out_file:
        out_file.write(IMAGE)


for name, make, why in (
        ("a bare store", bare, ""),
        ("another version", lambda p: write_save_point(p, IMAGE, version=4), "of version 2 or 3"),
        ("another length", lambda p: write_save_point(p, IMAGE, length=1), "as long as"),
        ("a changed image", lambda p: write_save_point(p, IMAGE, summed=b"x"), "its check"),
        ("an image that is no store", lambda p: write_save_point(p, b"x" * 512), "")):
    make(torn)
    status, out, err = run(CHECK, "judge", "--trace", os.path.join(SCRATCH, "trace.ndjson"),
                           "--replies", os.path.join(SCRATCH, "replies.jsonl"),
                           "--store", torn)
    check("%s is an input error" % name,
          status == 2 and "cannot read the save point" in err and why in err, err)
write_save_point(torn, IMAGE, version=3)
third = run(CHECK, *BASE, "--store", torn)
write_save_point(torn, IMAGE, version=2)
check("a save point of version 3 is read as one of version 2",
      third == run(CHECK, *BASE, "--store", torn) and third[0] == 0 and third[1], third)
status, _, err = run(CHECK, *BASE, "--store", os.path.join(SCRATCH, "replies.jsonl"))
check("a file that is no database is an input error", status == 2, err)
status, _, err = run(CHECK, *BASE, "--store", path, "--store", path, "--store", path)
check("three save points are a usage error", status == 2 and "at most two" in err, err)


# Nothing passes on nothing.
def stored_form(events, *more):
    """The events as a run's file from Weaver Web's store holds them."""
    bodies = [{"run": {}}] + [{"event": e} for e in events] + list(more) + [{"end": {}}]
    return [dict({"n": n, "prev": "0" * 64}, **body) for n, body in enumerate(bodies, 2)]


replies = [line for line, _ in GOOD["turns"].values()]
events = [e for _, turn_events in GOOD["turns"].values() for e in turn_events]
expect("an empty replies file", GOOD, 2, "holds no lines", replies=[])
for phase in SCRIPT:
    expect("replies with no %s phase" % phase, GOOD, 2, "no %s phase" % phase,
           replies=[r for r in replies if r["phase"] != phase])
expect("a partial phase", GOOD, 2, "holds %d of %d" % (len(FINDS) - 1, len(FINDS)),
       replies=[r for r in replies if (r["phase"], r["index"]) != ("again", 0)])
expect("a turn named twice", GOOD, 2, "named twice", replies=replies + replies[:1])
expect("an empty trace", GOOD, 2, "holds no lines", trace=[])
expect("a run's file from Weaver Web's store", GOOD, 0, "%d ok" % TOTAL,
       trace=stored_form(events))
expect("a run's file that lost lines", GOOD, 2, "events were lost",
       trace=stored_form(events, {"gap": {"lines": 1}}))
expect("a trace with no loop.ask", GOOD, 2, "no loop.ask",
       trace=[e for e in events if e["kind"] != "loop.ask"])
expect("a turn missing from the trace", GOOD, 2, "not whole",
       trace=[e for e in events if (e["run"], e["turn"]) != (RUNS["lost"], "t-1")])
expect("another text in the reply line", GOOD, 2, "not the script's",
       replies=[dict(replies[0], text="x", sent_sha256=sha("x"))] + replies[1:])
expect("another request on the trace",
       broken(lambda m: event(m, FIRST, "turn.started")["payload"].update(request="x")), 2,
       "another text")


def in_run(phase, run_name):
    def edit(made):
        for (name, _), (line, turn_events) in made["turns"].items():
            if name == phase:
                line["run"], line["turn"] = run_name, "u" + line["turn"]
                for e in turn_events:
                    e.update(run=run_name, turn=line["turn"])
    return broken(edit)


expect("two phases in one load", in_run("again", RUNS["lines"]), 2, "four loads")
expect("phases out of order", in_run("lost", "2026-12-25T09:00:00.000Z-a1-late"), 2,
       "four loads")

status, _, _ = run(CHECK, "judge", "--replies", os.path.join(SCRATCH, "replies.jsonl"))
check("no trace named is a usage error", status == 2)
status, _, _ = run(CHECK, "talk", "a1")
check("a phase that is none is a usage error", status == 2)
status, _, err = run(CHECK, "lines", "a1", "--socket", os.path.join(SCRATCH, "none.sock"))
check("no gate ends with 1", status == 1, err)


def gate_answers(kind, wanted):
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
    status, _, err = run(CHECK, "lost", "a1", "--socket", path)
    server.close()
    check("a %s turn ends with %d" % (kind, wanted), status == wanted, err)


gate_answers("refused", 4)
gate_answers("stopped", 4)
with open(CHECK) as source:
    status, _, err = run("-", "lines", "bad name", stdin=source)
check("check.py runs from standard input", status == 2 and "one agent name" in err, err)

print("%d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
