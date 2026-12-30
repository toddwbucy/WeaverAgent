#!/usr/bin/env python3
"""The lines that add, change, remove and find, sent to an agent, and the judge of them.
Standard library only.

    check.py lines|again|lost|after AGENT [--bound SECONDS] [--socket PATH]
    check.py judge --trace FILE... --replies FILE [--store BEFORE [--store AFTER]]

See README.md beside this file. Exit status: 0 every expected thing holds; 1 one fails,
or the gate cannot be reached; 2 a usage or input error; 3 something was not readable
(judge), or no answer within the bound (send); 4 the agent stopped or refused a turn.
"""
import hashlib
import json
import os
import re
import socket
import sqlite3
import sys
import time

# The gate's line bound (weaver-gate-Spec section 4), as deploy/turn.py holds it.
LINE_BOUND = 48_894
BOUND = 900

# A line that is not understood gets the forms of its own verb, and "/find" alone all.
HEAD, EVERY = "Write one of these:", "To see every line: /find"
KEPT = ("What is written is kept at the next save, which is at the unload. A crash before "
        "that loses it.")
FORMS = {
    "/find": (
        "/find conversations",
        "/find conversations before 9",
        "/find conversations locker code",
        "/find conversation 3",
        "/find conversation 3.15",
        "/find notes",
        "/find notes before 30",
        "/find notes locker code",
        "/find note 7",
        "/find working",
        "/find working inventory",
    ),
    "/add": (
        "/add note The locker code is 7194.",
        "/add working inventory, lamp, 2, brass",
    ),
    "/change": (
        "/change note 7 The locker code is 7195.",
        "/change working inventory, lamp, 3",
    ),
    "/remove": (
        "/remove note 7",
        "/remove working inventory, lamp",
    ),
}


def forms(line):
    """The answer to a line of one of the four verbs that is not understood."""
    if line == "/find":
        return "\n".join((HEAD,) + sum(FORMS.values(), ()) + (KEPT,))
    verb = line.split()[0].lower()
    return "\n".join((HEAD,) + FORMS[verb] + ((KEPT,) if verb != "/find" else ()) + (EVERY,))

TOO_LONG = "A place and a name are at most 200 characters each."

# Each line and what it means. A new agent numbers its notes from 1 and never gives a
# number again, so the numbers stand here.


def understood(line, what, *given):
    return (line, what) + given


def not_understood(*lines):
    return [(line, "say", forms(line)) for line in lines]


def add_note(line, text):
    return understood(line, "add_note", text)


def plain_note(text):
    return add_note("/add note " + text, text)


# Past 2000 characters, so a list cuts it at 200 and a search at 2000.
LEDGER = "Orchard ledger: " + "quince " * 300 + "done."

# The forms of /find. The first load ends with them and the second sends them alone.
FINDS = [
    ("/find notes", "find_notes", None),
    ("/find notes before 6", "find_notes", 6),
    ("/find notes before 1", "find_notes", 1),
    ("/find notes shelf label", "search", ["shelf", "label"]),
    ("/find notes quince", "search", ["quince"]),
    ("/find notes vexholm", "search", ["vexholm"]),
    ("/find note 1", "find_note", 1),
    ("/find note 3", "find_note", 3),
    ("/find working", "places"),
    ("/find working inventory", "place", "inventory"),
    ("/find working shed", "place", "shed"),
    ("/find working cellar", "place", "cellar"),
]

SCRIPT = {
    "lines": [
        ("/find notes", "find_notes", None),
        ("/find working", "places"),
        plain_note("The locker code is 7194."),
        add_note("/ADD Note: the ferry leaves from pier 3, keep it?",
                 "the ferry leaves from pier 3, keep it?"),
        plain_note("The kiln rota:\nMonday is Ostrey.\nFriday is nobody."),
        plain_note(LEDGER),
        ("/find notes", "find_notes", None),
        ("/find notes ferry locker?", "search", ["locker", "ferry"]),
        ("/find notes quince", "search", ["quince"]),
        ("/find notes vexholm", "search", ["vexholm"]),
        ("/find note 1", "find_note", 1),
        ("/change note 1 The locker code is 7195.", "change_note", 1,
         "The locker code is 7195."),
        ("/change note 2: the ferry leaves from pier 4", "change_note", 2,
         "the ferry leaves from pier 4"),
        ("/find note 1.", "find_note", 1),
        ("/remove note 3", "remove_note", 3),
        ("/find note 3", "find_note", 3),
        ("/remove note 3", "remove_note", 3),
        ("/change note 3 The kiln is cold.", "change_note", 3, "The kiln is cold."),
        plain_note("A passing thought about the teapot."),
        ("/remove note 5.", "remove_note", 5),
        plain_note("The teapot lid is blue."),
    ] + [plain_note("Shelf label %d reads plum." % n) for n in range(7, 20)] + [
        ("/add working inventory, lamp, 2, brass", "add_working", "inventory", "lamp",
         "brass", 2),
        ("/add working inventory, map", "add_working", "inventory", "map", None, None),
        ("/add working inventory, rope, 40", "add_working", "inventory", "rope", None, 40),
        ("/add working shed, oar, ash wood, two of them.", "add_working", "shed", "oar",
         "ash wood, two of them.", None),
        ("/add working inventory., coin?, 0", "add_working", "inventory", "coin", None, 0),
        ("/add working inventory, lamp, 9, tin", "add_working", "inventory", "lamp", "tin", 9),
        ("/change working inventory, lamp, 3", "change_working", "inventory", "lamp",
         None, 3),
        ("/change working inventory, map, torn at the fold", "change_working", "inventory",
         "map", "torn at the fold", None),
        ("/change working inventory, lamp, 1, dented brass", "change_working", "inventory",
         "lamp", "dented brass", 1),
        ("/remove working inventory, rope.", "remove_working", "inventory", "rope"),
        ("/remove working inventory, rope", "remove_working", "inventory", "rope"),
        ("/change working inventory, rope, 5", "change_working", "inventory", "rope",
         None, 5),
        ("/add working %s, lamp" % ("p" * 201), "say", TOO_LONG),
    ] + not_understood(
        "/find", "/find locker", "/find conversation", "/find conversations what is it",
        "/find note", "/find note seven", "/find note 1234567890", "/find notes what is it",
        "/add", "/add note", "/add the locker code", "/add notes about the kiln",
        "/add working", "/add working inventory", "/add working , lamp",
        "/add working inventory, ?!",
        "/change", "/change the locker code", "/change note 1", "/change note 1,7196",
        "/change note one 7196", "/change working inventory, lamp",
        "/remove", "/remove conversation 1", "/remove note", "/remove note 1 2",
        "/remove working inventory", "/remove working inventory, lamp, 2",
    ) + FINDS,
    "again": FINDS,
    "lost": [plain_note("The spare key is under the third flowerpot.")],
    "after": [
        ("/find notes", "find_notes", None),
        ("/find note 20", "find_note", 20),
        ("/find notes flowerpot", "search", ["flowerpot"]),
        ("/find working inventory", "place", "inventory"),
    ],
}
PHASES = ("lines", "again", "lost", "after")
# The number the lost note is given.
LOST_NUMBER = 20


def texts(phase):
    return [step[0] for step in SCRIPT.get(phase, [])]


class Stop(Exception):
    """An ending with a status: the message and the exit code."""

    def __init__(self, message, status=2):
        super().__init__(message)
        self.status = status


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


# Sending. The dialing, the bound and the reading are tools/bare-baseline/drive.py's,
# copied because this file is run from standard input and can import no sibling.

def gate_path(agent):
    base = os.environ.get("WEAVER_ADMIN_CONFIG") or "/etc/weaver/admin"
    path = os.path.join(base, agent, "coordination-root")
    try:
        with open(path, encoding="utf-8") as f:
            root = f.read().strip()
    except OSError as e:
        raise Stop("cannot read %s: %s" % (path, e.strerror or e))
    if not root:
        raise Stop("%s names no directory" % path)
    return os.path.join(root, "weaver.run", agent, "gate", "gate.sock")


def ask(path, line, bound):
    """One request line to the gate and its answer line back, the bound over the whole."""
    deadline = time.monotonic() + bound

    def left():
        seconds = deadline - time.monotonic()
        if seconds <= 0:
            raise socket.timeout()
        return seconds

    received = bytearray()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        try:
            s.settimeout(left())
            s.connect(path)
            s.settimeout(left())
            s.sendall(line + b"\n")
            while b"\n" not in received:
                s.settimeout(left())
                chunk = s.recv(65536)
                if not chunk:
                    break
                received += chunk
        except socket.timeout:
            raise Stop("no answer within %d seconds" % bound, 3)
        except OSError as e:
            raise Stop("the gate at %s: %s" % (path, e), 1)
    if b"\n" not in received:
        raise Stop("the gate closed without an answer", 1)
    return bytes(received).split(b"\n")[0]


def send(phase, args):
    if not args or not re.fullmatch(r"[A-Za-z0-9_-]+", args[0]):
        raise Stop("%s takes one agent name" % phase)
    rest = args[1:]
    named = dict(zip(rest[::2], rest[1::2]))
    if len(rest) % 2 or set(named) - {"--bound", "--socket"}:
        raise Stop("the options are --bound SECONDS and --socket PATH")
    bound = named.get("--bound", str(BOUND))
    if not re.fullmatch(r"[1-9][0-9]*", bound):
        raise Stop("--bound is a count of seconds")
    path = named.get("--socket") or gate_path(args[0])
    for index, text in enumerate(texts(phase)):
        line = json.dumps({"text": text}).encode()
        if len(line) > LINE_BOUND:
            raise Stop("turn %d is past the gate's line bound" % index)
        answer = ask(path, line, int(bound))
        try:
            close = json.loads(answer)
            kind, run, turn = close["kind"], close.get("run"), close.get("turn")
        except (ValueError, KeyError, TypeError):
            raise Stop("turn %d: the answer is not a close: %r" % (index, answer[:200]), 1)
        if kind in ("stopped", "refused"):
            raise Stop("turn %d: the agent %s it: %r" % (index, kind, answer[:200]), 4)
        reply = close.get("text") if kind == "answered" else ""
        if (kind not in ("answered", "ended") or not isinstance(reply, str)
                or not isinstance(run, str) or not isinstance(turn, str)):
            raise Stop("turn %d: the close cannot be read: %r" % (index, answer[:200]), 1)
        print(json.dumps({"phase": phase, "index": index, "text": text, "sent_sha256": sha(text),
                          "run": run, "turn": turn, "reply": reply}), flush=True)
    return 0


def json_lines(path):
    try:
        with open(path, encoding="utf-8") as f:
            found = [json.loads(line) for line in f if line.strip()]
    except (OSError, ValueError) as e:
        raise Stop("cannot read %s: %s" % (path, e))
    if not found or not all(isinstance(line, dict) for line in found):
        raise Stop("%s holds no lines of JSON objects" % path)
    return found


def events_of(path):
    """The events of a trace file: the agent's own lines, or a run's file from Weaver Web's
    store, whose lines hold `n`, `prev` and one body, here `event` (the operator contract,
    section 8.5.1). The chain is WeaverAnalysis's to check, but a gap is refused."""
    for line in json_lines(path):
        if "n" not in line or "prev" not in line:
            yield line
        elif "event" in line:
            yield line["event"]
        elif "gap" in line or "malformed" in line:
            raise Stop("%s says at line %r that events were lost" % (path, line["n"]))


def read_trace(paths):
    """The events of each turn, by (run, turn), in sequence order."""
    turns, asks = {}, 0
    for path in paths:
        for event in events_of(path):
            asks += event.get("kind") == "loop.ask"
            if event.get("turn") is None:
                continue
            try:
                event["sequence"] = int(event["sequence"])
                turns.setdefault((event["run"], event["turn"]), []).append(event)
            except (KeyError, TypeError, ValueError):
                raise Stop("%s holds an event with no run or sequence" % path)
    if not asks:
        raise Stop("the trace holds no loop.ask: it is not this loop's, or not elected")
    for events in turns.values():
        events.sort(key=lambda event: event["sequence"])
    return turns


def read_replies(path, turns):
    """The reply lines by phase and index, each checked against the script and the trace."""
    phases, joined = {}, set()
    for line in json_lines(path):
        phase, index = line.get("phase"), line.get("index")
        script = texts(phase)
        if not isinstance(index, int) or not 0 <= index < len(script):
            raise Stop("a reply line names no turn of the script: %r %r" % (phase, index))
        name = "%s %d" % (phase, index)
        if line.get("text") != script[index] or line.get("sent_sha256") != sha(script[index]):
            raise Stop("%s: the text sent is not the script's" % name)
        if not all(isinstance(line.get(k), str) for k in ("run", "turn", "reply")):
            raise Stop("%s: no run, turn or reply" % name)
        key = (line["run"], line["turn"])
        if index in phases.setdefault(phase, {}) or key in joined:
            raise Stop("%s: named twice, or its run and turn are" % name)
        joined.add(key)
        phases[phase][index] = line
        events = turns.get(key)
        if not events or not any(e.get("kind") == "turn.closed" for e in events):
            raise Stop("%s: its turn %s of %s is not whole in the trace" % (name, key[1], key[0]))
        requests = [(event.get("payload") or {}).get("request") for event in events
                    if event.get("kind") == "turn.started"]
        if any(isinstance(r, str) and sha(r) != line["sent_sha256"] for r in requests):
            raise Stop("%s: the trace's turn was asked another text" % name)
        line["request_read"] = any(isinstance(r, str) for r in requests)
    for phase in PHASES:
        if phase not in phases:
            raise Stop("the replies hold no %s phase" % phase)
        if len(phases[phase]) != len(texts(phase)):
            raise Stop("the %s phase holds %d of %d turns"
                       % (phase, len(phases[phase]), len(texts(phase))))
    runs = []
    for phase in PHASES:
        found = {line["run"] for line in phases[phase].values()}
        if len(found) != 1:
            raise Stop("the %s phase is of %d loads, not one" % (phase, len(found)))
        runs += found
    if runs != sorted(set(runs)):
        raise Stop("lines, again, lost and after are not four loads in that order")
    return phases


# What each line must do, held against the rows the lines before it should have left.

def shown(text, room):
    return text if len(text) <= room else text[:room] + " [cut]"


def about(row):
    there = [] if row["amount"] is None else ["%d" % row["amount"]]
    if row["value"] is not None:
        there.append(shown(re.sub(r"\s+", " ", row["value"]), 200))
    return ", ".join(there)


def stopped(sentence):
    return sentence if sentence.endswith(".") else sentence + "."


def asked(query, **params):
    return ("query", query, dict(params, caller="operator"))


def note_asked(number):
    return asked("note", number=number)


def thing_asked(place, name):
    return asked("working_thing", place=place, name=name)


# The mark of what a line holds. The lines go as the gate-con account, which is not the
# operator's, so the harness marks their words `external` (state-management-spec-15
# VB-ORIGIN, rule 1).
ORIGIN = "external"


class World:
    """The two tables as the lines should leave them. A row's `turn` and `at` are the
    ones its write was recorded with."""

    def __init__(self):
        self.notes, self.working, self.last = {}, {}, 0

    def step(self, what, given, stamp):
        """(reply, asks, write) for one line. An ask is ("query", name, params) or
        ("change", name, values, value). A write is None, or (kind, table, write,
        values without the harness's three, before). stamp is (turn, at)."""
        return getattr(self, "do_" + what)(stamp, *given)

    def do_say(self, stamp, sentence):
        return sentence, [], None

    def stamped(self, **row):
        return dict(row, origin=ORIGIN)

    def write(self, kind, table, name, values, before):
        ask = ("change", name, values, {"landed": True})
        return ask, (kind, table, name, values, before)

    def do_add_note(self, stamp, text):
        self.last += 1
        number = self.last
        ask, write = self.write("state.append", "notes", "add_note", {"note": text}, None)
        self.notes[number] = self.stamped(id=number, note=text, turn=stamp[0], at=stamp[1])
        return ("Note %d is added: %s" % (number, shown(text, 4000)),
                [ask, asked("notes", before=1000000000, most=1), note_asked(number)], write)

    def no_note(self, number):
        return ("There is no note %d. Nothing was changed. To see them all: /find notes"
                % number, [note_asked(number)], None)

    def do_change_note(self, stamp, number, text):
        old = self.notes.get(number)
        if old is None:
            return self.no_note(number)
        ask, write = self.write("state.change", "notes", "change_note",
                                {"id": number, "note": text}, old)
        self.notes[number] = self.stamped(id=number, note=text, turn=stamp[0], at=stamp[1])
        return ("Note %d is changed.\nBefore: %s\nNow: %s"
                % (number, shown(old["note"], 4000), shown(text, 4000)),
                [note_asked(number), ask, note_asked(number)], write)

    def do_remove_note(self, stamp, number):
        old = self.notes.pop(number, None)
        if old is None:
            return self.no_note(number)
        ask, write = self.write("state.remove", "notes", "remove_note", {"id": number}, old)
        return ("Note %d is removed. It said: %s" % (number, shown(old["note"], 4000)),
                [note_asked(number), ask], write)

    def do_find_note(self, stamp, number):
        row = self.notes.get(number)
        reply = ("There is no note %d. To see them all: /find notes" % number if row is None
                 else "Note %d  %s\n%s" % (number, row["at"][:10], row["note"]))
        return reply, [note_asked(number)], None

    def do_find_notes(self, stamp, before):
        asks = [asked("notes", before=before or 1000000000, most=15)]
        below = sorted((n for n in self.notes if before is None or n < before), reverse=True)
        rows, total = below[:15], len(self.notes)
        if not rows:
            if before is None:
                return ("There are no notes yet. To add one: /add note The locker code is "
                        "7194.", asks, None)
            return "There is no note before %d." % before, asks, None
        if len(rows) < total:
            out = ["Showing %d of %d notes, the newest first." % (len(rows), total)]
        else:
            out = ["1 note." if total == 1 else "%d notes, the newest first." % total]
        for number in rows:
            row = self.notes[number]
            out.append("%4d  %s  %s%s" % (number, row["at"][:10],
                                          re.sub(r"\s+", " ", row["note"][:200]),
                                          " [cut]" if len(row["note"]) > 200 else ""))
        out.append("To read one whole: /find note %d" % rows[0])
        if len(below) > len(rows):
            out.append("For older ones: /find notes before %d" % rows[-1])
        return "\n".join(out), asks, None

    def do_search(self, stamp, words):
        asks = [asked("search_notes", words=words, most=6)]
        hits = []
        for number, row in self.notes.items():
            bare = row["note"].lower().replace("\u2019", "'")
            count = sum(word in bare for word in words)
            if count:
                hits.append((count, number))
        if not hits:
            return "No note holds: %s." % ", ".join(words), asks, None
        out = "Notes that hold: %s." % ", ".join(words)
        for _, number in sorted(hits, reverse=True)[:6]:
            row = self.notes[number]
            said = row["note"][:2000]
            out += "\n\nNote %d  %s\n%s%s" % (number, row["at"][:10], said,
                                             " [cut]" if len(said) == 2000 else "")
        return out, asks, None

    def do_add_working(self, stamp, place, name, value, amount):
        values = {"place": place, "name": name, "value": value, "amount": amount}
        old = self.working.get((place, name))
        if old is not None:
            head = "%s holds %s already" % (place, name)
            if about(old):
                head += ": " + about(old)
            return ("%s Nothing was changed. To change it: /change working %s, %s, ..."
                    % (stopped(head), place, name),
                    [("change", "add_working", values, {"refused": "row-stands"}),
                     thing_asked(place, name)], None)
        ask, write = self.write("state.append", "working", "add_working", values, None)
        row = self.stamped(turn=stamp[0], at=stamp[1], **values)
        self.working[place, name] = row
        head = "%s now holds %s" % (place, name)
        if about(row):
            head += ": " + about(row)
        return stopped(head), [ask, thing_asked(place, name)], write

    def no_thing(self, place, name):
        return ("There is no %s in %s. Nothing was changed. To see the place: /find working %s"
                % (name, place, place), [thing_asked(place, name)], None)

    def do_change_working(self, stamp, place, name, value, amount):
        old = self.working.get((place, name))
        if old is None:
            return self.no_thing(place, name)
        values = {"place": place, "name": name,
                  "value": old["value"] if value is None else value,
                  "amount": old["amount"] if amount is None else amount}
        ask, write = self.write("state.change", "working", "change_working", values, old)
        row = self.stamped(turn=stamp[0], at=stamp[1], **values)
        self.working[place, name] = row
        return ("%s in %s is changed.\nBefore: %s\nNow: %s"
                % (name, place, about(old) or "(nothing more)", about(row) or "(nothing more)"),
                [thing_asked(place, name), ask, thing_asked(place, name)], write)

    def do_remove_working(self, stamp, place, name):
        old = self.working.pop((place, name), None)
        if old is None:
            return self.no_thing(place, name)
        ask, write = self.write("state.remove", "working", "remove_working",
                                {"place": place, "name": name}, old)
        sentence = "%s is taken out of %s" % (name, place)
        if about(old):
            sentence += ". It was: " + about(old)
        return stopped(sentence), [thing_asked(place, name), ask], write

    def do_places(self, stamp):
        asks = [asked("working_places", most=51)]
        places = [place for place, _ in self.working]
        if not places:
            return ("Nothing is in the working data yet. To add something: /add working "
                    "inventory, lamp, 2, brass", asks, None)
        out = ["Places in the working data:"]
        for place in sorted(set(places)):
            count = places.count(place)
            out.append("%s: %d thing%s" % (place, count, "" if count == 1 else "s"))
        return "\n".join(out), asks, None

    def do_place(self, stamp, place):
        asks = [("query", "working_in", {"place": place, "most": 51})]
        names = sorted(name for at, name in self.working if at == place)
        if not names:
            return ("There is nothing in %s. To see the places: /find working" % place,
                    asks, None)
        out = ["%s holds:" % place]
        for name in names:
            said = about(self.working[place, name])
            out.append(name + ": " + said if said else name)
        return "\n".join(out), asks, None


# What the record holds of a turn.

WRITES = ("state.append", "state.change", "state.remove")
# What no turn of these lines may record.
NEVER_RECORDED = ("model.request", "model.output", "message.user", "state.write")


def asks_of(events):
    """The turn's asks in order, or "unreadable" where the record does not say what one
    was. An ask that decodes, flushes or recalls stands as its own name."""
    found = []
    for event in events:
        if event.get("kind") != "loop.ask":
            continue
        payload = event.get("payload")
        if not isinstance(payload, dict) or "ask" not in payload:
            return "unreadable"
        arguments = payload.get("arguments")
        if payload["ask"] == "query":
            if not isinstance(arguments, dict) or not isinstance(arguments.get("params"), dict):
                return "unreadable"
            params = dict(arguments["params"])
            if "words" in params:
                params["words"] = json.loads(params["words"])
            found.append(("query", arguments.get("name"), params))
        elif payload["ask"] == "change_state":
            if (not isinstance(arguments, dict) or not isinstance(arguments.get("values"), dict)
                    or "value" not in payload):
                return "unreadable"
            found.append(("change", arguments.get("name"), arguments["values"],
                          payload["value"]))
        else:
            found.append(payload["ask"])
    return found


def recorded_at(events, run):
    """The time the turn's write was recorded with; where it holds none, the turn's own
    time, and where it has none, the day its load began."""
    for event in events:
        if event.get("kind") in WRITES:
            payload = event.get("payload")
            values = payload.get("values") if isinstance(payload, dict) else None
            if isinstance(values, dict) and isinstance(values.get("at"), str):
                return values["at"]
    for event in events:
        if isinstance(event.get("wall_ms"), int):
            return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(event["wall_ms"] // 1000))
    return run[:10]


def same_members(got, want):
    """Whether two rows agree, a member that is null and one that is left out alike."""
    return isinstance(got, dict) and all(got.get(k) == want.get(k) for k in set(got) | set(want))


def recorded(events, write, stamp, run):
    """Whether the turn's record of its write is the one due, and nothing else names one:
    True, False or "unreadable"."""
    records = [e for e in events if e.get("kind") in WRITES]
    asks = [e for e in events if e.get("kind") == "loop.ask"]
    if not all(isinstance(e.get("payload"), dict) for e in records + asks):
        return "unreadable"
    changes = [e for e in asks if e["payload"].get("ask") == "change_state"]
    named = [e for e in asks if "written" in e["payload"]]
    if write is None:
        return not records and not named
    kind, table, name, values, before = write
    if len(records) != 1 or len(changes) != 1 or named != changes:
        return False
    record, ask, payload = records[0], changes[0], records[0]["payload"]
    if (record["kind"] != kind or record["sequence"] >= ask["sequence"]
            or payload.get("table") != table
            or payload.get("append" if kind == "state.append" else "write") != name
            or payload.get("origin") != ORIGIN):
        return False
    if kind != "state.remove":
        values = dict(values, turn=stamp[0], at=stamp[1], origin=ORIGIN)
        if not re.match(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T", stamp[1]):
            return False
    if not same_members(payload.get("values"), values):
        return False
    if before is None:
        if "before" in payload:
            return False
    elif not same_members(payload.get("before"), before):
        return False
    written = ask["payload"]["written"]
    return (isinstance(written, dict) and set(written) == {"run", "sequence"}
            and written["run"] == run and str(written["sequence"]) == str(record["sequence"]))


def closed(events, reply):
    """Whether the turn closed clean with the reply as the loop's own text."""
    payload = [e for e in events if e.get("kind") == "turn.closed"][-1].get("payload")
    if not isinstance(payload, dict):
        return "unreadable"
    return payload.get("close") == "clean" and payload.get("reply_text") == reply


# The save points.

# The versions of the file that this reads (crates/weaver-state/src/save_point.rs): one
# line of JSON that is the stamp, one that holds the check, and the image of the store.
# Version 3 names the agent's files in its stamp, which this does not read.
SAVE_POINT_VERSIONS = (2, 3)

COLUMNS = {"notes": ("id", "note", "turn", "at", "origin"),
           "working": ("place", "name", "value", "amount", "turn", "at", "origin")}


def image_of(path):
    """The store's image in a save point, its length and its check held."""
    with open(path, "rb") as f:
        parts = f.read().split(b"\n", 2)
    if len(parts) != 3:
        raise ValueError("it has no stamp line and check line")
    stamp, check, image = parts
    held, sum_ = json.loads(stamp), json.loads(check)
    if not isinstance(held, dict) or held.get("weaver-save-point") not in SAVE_POINT_VERSIONS:
        raise ValueError("it is not a save point of version %d or %d" % SAVE_POINT_VERSIONS)
    if held.get("image") != len(image):
        raise ValueError("its image is not as long as its stamp says")
    if sum_ != {"check": hashlib.sha256(stamp + b"\n" + image).hexdigest()}:
        raise ValueError("it fails its check")
    return image


def stored(path):
    """The rows of the two tables of a save point, read and never written."""
    try:
        image = image_of(path)
        store = sqlite3.connect(":memory:")
        try:
            store.deserialize(image)
            return {table: [dict(zip(columns, row)) for row in store.execute(
                "SELECT %s FROM %s ORDER BY 1, 2" % (", ".join(columns), table))]
                for table, columns in COLUMNS.items()}
        finally:
            store.close()
    except (OSError, ValueError, sqlite3.Error) as e:
        raise Stop("cannot read the save point %s: %s" % (path, e))


def word(value):
    return "not readable" if value == "unreadable" else "yes" if value else "no"


def judge(args):
    named, name = {"--trace": [], "--replies": [], "--store": []}, None
    for arg in args:
        if arg in named:
            name = arg
        elif name is None or arg.startswith("--"):
            raise Stop("judge does not take %r" % arg)
        else:
            named[name].append(arg)
    if not named["--trace"] or len(named["--replies"]) != 1 or len(named["--store"]) > 2:
        raise Stop("judge takes --trace FILE..., --replies FILE and at most two --store FILE")
    turns = read_trace(named["--trace"])
    phases = read_replies(named["--replies"][0], turns)
    stores = [(path, stored(path)) for path in named["--store"]]
    verdicts = []

    def verdict(label, checks):
        """checks: (name, True, False or "unreadable")."""
        values = [value for _, value in checks]
        result = "FAIL" if False in values else "NOT READABLE" if "unreadable" in values else "ok"
        verdicts.append(result)
        print("%s: %s %s" % (label, " ".join("%s=%s" % (k, word(v)) for k, v in checks), result))

    world, kept, lost = World(), None, None
    for phase in PHASES:
        for index, step in enumerate(SCRIPT[phase]):
            line = phases[phase][index]
            run = line["run"]
            events = turns[run, line["turn"]]
            stamp = ("%s/%s" % (run, line["turn"]), recorded_at(events, run))
            if phase == "lost":
                # The crash takes this write out of the store, so the lines after it
                # are held against the rows as they stood.
                kept = (dict(world.notes), dict(world.working), world.last)
            reply, asks, write = world.step(step[1], step[2:], stamp)
            got = asks_of(events)
            record = recorded(events, write, stamp, run)
            checks = [
                ("reply", line["reply"] == reply),
                ("asks", "unreadable" if got == "unreadable" else got == asks),
                ("quiet", not any(e.get("kind") in NEVER_RECORDED for e in events)),
                ("record", record),
                ("closed", closed(events, line["reply"])),
            ]
            if not line["request_read"]:
                checks = [("request", "unreadable")] + checks
            verdict("%s %d %r" % (phase, index, line["text"][:60]), checks)
            if phase == "lost":
                lost = (line["text"], step[2], record)
                world.notes, world.working, world.last = kept
    count = len(FINDS)
    start = len(SCRIPT["lines"]) - count
    same = all(phases["lines"][start + i]["reply"] == phases["again"][i]["reply"]
               for i in range(count))
    verdict("the next load answers /find as the first did", [("same", same)])

    want = {"notes": [world.notes[n] for n in sorted(world.notes)],
            "working": [world.working[k] for k in sorted(world.working)]}
    text, note, record = lost
    for path, rows in stores:
        verdict("store %s" % path,
                [(table, rows[table] == want[table]) for table in COLUMNS])
    held = [path for path, rows in stores if any(row["note"] == note for row in rows["notes"])]
    for path in held:
        verdict("the lost note stands in %s, so the crash lost nothing to judge" % path,
                [("lost", False)])
    if record is True and not held:
        where = ("is not in the store after the crash" if len(stores) == 2
                 else "was not looked for in a save point taken after the crash")
        print("lost: note %d is in the record and %s. This is the known limit of a write "
              "before a crash, not a fault." % (LOST_NUMBER, where))
    if not stores:
        print("no --store: the tables were not judged")
    print("%d ok, %d FAIL, %d NOT READABLE" % tuple(
        verdicts.count(v) for v in ("ok", "FAIL", "NOT READABLE")))
    return 1 if "FAIL" in verdicts else 3 if "NOT READABLE" in verdicts else 0


def main(argv):
    try:
        if argv[:1] and argv[0] in PHASES:
            return send(argv[0], argv[1:])
        if argv[:1] == ["judge"]:
            return judge(argv[1:])
        raise Stop(__doc__)
    except Stop as e:
        print(e, file=sys.stderr)
        return e.status
    except (AttributeError, KeyError, IndexError, TypeError, ValueError) as e:
        print("an input line has an unexpected shape: %r" % e, file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
