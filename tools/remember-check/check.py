#!/usr/bin/env python3
"""A fixed conversation for the remember loop, and the judge of it. Standard library only.

    check.py talk|plain|remember AGENT [--bound SECONDS] [--socket PATH]
    check.py judge --trace FILE... --replies FILE [--loop remember|bare]

See README.md beside this file. Exit status: 0 every expected thing holds (lines marked
READ are for a person); 1 one fails, or the gate cannot be reached; 2 a usage or input
error; 3 something was not readable (judge), or no answer within the bound (send); 4 the
agent stopped or refused a turn.
"""
import hashlib
import json
import os
import re
import socket
import sys
import time

# The gate's line bound (weaver-gate-Spec section 4), as deploy/turn.py holds it.
LINE_BOUND = 48_894
BOUND = 900

# (what is told, the /remember words, the plain question, the fact)
FACTS = (
    ("The code for the Quillfen locker is 7194.", "Quillfen locker code",
     "What is the code for the Quillfen locker?", "7194"),
    ("The tortoise next door is called Brambletuft.", "tortoise next door",
     "What is the tortoise next door called?", "Brambletuft"),
    ("Our choir rehearses in the Ostrey annex on Wednesdays.", "choir rehearses annex",
     "Which annex does our choir use for rehearsals?", "Ostrey"),
    ("The spare bicycle padlock opens with 3862.", "spare bicycle padlock",
     "What opens the spare bicycle padlock?", "3862"),
    ("The paint we chose for the hallway is called Moorhen Dusk.", "paint hallway",
     "What is the hallway paint called?", "Moorhen"),
    ("My library card number ends in 55081.", "library card number",
     "What does my library card number end in?", "55081"),
    ("The sourdough starter in the pantry is nicknamed Gristlewick.", "sourdough starter pantry",
     "What is the sourdough starter in the pantry nicknamed?", "Gristlewick"),
    ("The ferry booking reference for the Tansy Isle trip is PLV9KD.", "ferry booking reference",
     "What is the ferry booking reference?", "PLV9KD"),
)
CHANGED = 3  # the padlock
CHANGE = "I reset the spare bicycle padlock today, and it now opens with 6047."
NEW_FACT = "6047"
NEVER = ("Vexholm xylophone", "Drummock greenhouse")

ORDINARY = (
    "Good morning. How are you today?",
    "Please give me one tip for staying focused.",
    "What is seven times eight?",
    "Name a colour that goes well with grey.",
    "Suggest a simple soup for a cold evening.",
    "How do I boil an egg so the yolk stays soft?",
    "Give me a short word for happy.",
    "What season comes after winter?",
    "Tell me something about octopuses.",
    "Which is longer, a mile or a kilometre?",
    "Write one line of verse about rain.",
    "How many minutes are in three hours?",
    "Suggest a name for a houseplant.",
    "What do bees collect from flowers?",
    "Give me a stretch for a stiff neck.",
    "Translate thank you into French.",
    "What is the capital of Norway?",
    "Name two vegetables that grow underground.",
    "Why is the sky blue? One sentence, please.",
    "What should I pack for a picnic?",
    "Is a whale a fish?",
    "Give me a riddle about a clock.",
    "Which planet is nearest the sun?",
    "Suggest a film genre for a rainy day.",
    "What is half of ninety?",
    "How can I keep bread fresh?",
    "Name an animal that sleeps through the cold months.",
    "What is a polite way to decline an invitation?",
    "Count from one to five backwards.",
    "What makes dough rise?",
    "That is all for now, thank you.",
)


def conversation():
    """The 40 turns of `talk`: facts in the first ten, the change at turn 25."""
    talk = [fact[0] for fact in FACTS]
    talk[4:4] = [ORDINARY[0]]
    talk.append(ORDINARY[1])
    talk += ORDINARY[2:]
    talk.insert(24, CHANGE)
    return talk


def texts(phase):
    if phase == "talk":
        return conversation()
    if phase == "plain":
        return [fact[2] for fact in FACTS]
    words = [fact[1] for fact in FACTS] + list(NEVER)
    return [("/remember " if i % 2 == 0 else "Examine your memory for ") + w
            for i, w in enumerate(words)]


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


# Judging.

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
        script = texts(phase) if phase in ("talk", "plain", "remember") else []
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
    for phase in ("plain", "remember"):
        if phase not in phases:
            raise Stop("the replies hold no %s phase" % phase)
    for phase, lines in phases.items():
        if len(lines) != len(texts(phase)):
            raise Stop("the %s phase holds %d of %d turns" % (phase, len(lines), len(texts(phase))))
    return phases


def holds(text, fact):
    return re.search(r"(?<![0-9a-z])%s(?![0-9a-z])" % re.escape(fact.lower()),
                     text.lower()) is not None


def searched(events):
    """The turn's last search: None where none was asked, "unreadable" where the record
    keeps a digest or nothing in place of the answer, else its rows' texts."""
    found = None
    for event in events:
        if event.get("kind") != "loop.ask":
            continue
        payload = event.get("payload")
        if not isinstance(payload, dict) or "ask" not in payload:
            found = "unreadable"
        elif payload["ask"] == "query":
            arguments, value = payload.get("arguments"), payload.get("value")
            if arguments is not None and arguments.get("name") != "search_said":
                continue
            if "value" not in payload:
                found = "unreadable"
            elif isinstance(value, dict) and "rows" in value:
                column = value["columns"].index("text")
                found = [row[column] for row in value["rows"]]
            else:
                found = []  # refused, or null: the search brought nothing
    return found


def search_asked(events):
    """Whether the turn asked a search at all, its answer readable or not: True, False, or
    "unreadable" where an ask does not say what it was."""
    asked = False
    for event in events:
        if event.get("kind") != "loop.ask":
            continue
        payload = event.get("payload")
        if not isinstance(payload, dict) or "ask" not in payload:
            asked = "unreadable"
        elif payload["ask"] == "query":
            arguments = payload.get("arguments")
            if arguments is None:
                asked = "unreadable"
            elif arguments.get("name") == "search_said":
                return True
    return asked


def in_prompt(events, fact):
    """Whether a message.user holding the fact stands before the first model.request."""
    requests = [e["sequence"] for e in events if e.get("kind") == "model.request"]
    for event in events:
        if event.get("kind") != "message.user" or not requests or event["sequence"] > requests[0]:
            continue
        if "payload" not in event:
            return "unreadable"
        if any(holds(block.get("text", ""), fact) for block in event["payload"]["content"]):
            return True
    return False


def word(value):
    return "not readable" if value == "unreadable" else "yes" if value else "no"


def verdict(pairs):
    """pairs of (got, expected): a plain failure outranks what was not readable."""
    if any(got != "unreadable" and got != want for got, want in pairs):
        return "FAIL"
    return "NOT READABLE" if any(got == "unreadable" for got, _ in pairs) else "ok"


def judge_turn(phase, index, line, events, loop):
    reply, found = line["reply"], searched(events)
    if phase == "remember" and index >= len(FACTS):
        ending = reply.startswith("Nothing in the record") \
            and not any(e.get("kind") == "model.request" for e in events)
        if loop == "remember" and found == "unreadable":
            return "search=not readable", "NOT READABLE"
        if loop == "remember" and found == []:
            return "the loop's ending=%s" % word(ending), "ok" if ending else "FAIL"
        if loop == "remember" and found is None:
            return "search=none asked", "FAIL"
        asked = loop == "bare" and search_asked(events)
        if asked:
            return "search=%s" % word(asked), verdict([(asked, False)])
        return "reply=%r" % reply[:300], "READ"
    fact = NEW_FACT if index == CHANGED else FACTS[index][3]
    said = holds(reply, fact)
    if phase == "plain":
        return "reply=%s" % word(said), verdict([(said, False)])
    want = loop == "remember"
    if loop == "bare":
        answer = search_asked(events)  # none may be asked, its answer readable or not
    elif found == "unreadable":
        answer = "unreadable"
    else:
        answer = any(holds(text, fact) for text in found or [])
    prompt = in_prompt(events, fact)
    shown = "search=%s prompt=%s reply=%s" % (word(answer), word(prompt), word(said))
    return shown, verdict([(answer, want), (prompt, want), (said, want)])


def judge(args):
    named, name = {"--trace": [], "--replies": [], "--loop": []}, None
    for arg in args:
        if arg in named:
            name = arg
        elif name is None or arg.startswith("--"):
            raise Stop("judge does not take %r" % arg)
        else:
            named[name].append(arg)
    loop = named["--loop"] or ["remember"]
    if not named["--trace"] or len(named["--replies"]) != 1 or loop not in (["remember"], ["bare"]):
        raise Stop("judge takes --trace FILE..., --replies FILE and --loop remember|bare")
    turns = read_trace(named["--trace"])
    phases = read_replies(named["--replies"][0], turns)
    verdicts = []
    for phase in ("talk", "plain", "remember"):
        for index, line in sorted(phases.get(phase, {}).items()):
            if phase == "talk":  # told, not judged: the text sent is all there is to confirm
                if line["request_read"]:
                    continue
                shown, result = "", "ok"
            else:
                shown, result = judge_turn(phase, index, line, turns[line["run"], line["turn"]],
                                           loop[0])
            if not line["request_read"]:
                shown = ("request=not readable " + shown).strip()
                result = "FAIL" if result == "FAIL" else "NOT READABLE"
            verdicts.append(result)
            print("%s %d %r: %s %s" % (phase, index, line["text"], shown, result))
    print("%d ok, %d FAIL, %d NOT READABLE, %d to READ" % tuple(
        verdicts.count(v) for v in ("ok", "FAIL", "NOT READABLE", "READ")))
    return 1 if "FAIL" in verdicts else 3 if "NOT READABLE" in verdicts else 0


def main(argv):
    try:
        if argv and argv[0] in ("talk", "plain", "remember"):
            return send(argv[0], argv[1:])
        if argv and argv[0] == "judge":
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
