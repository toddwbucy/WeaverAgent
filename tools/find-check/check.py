#!/usr/bin/env python3
"""Two short conversations, the lines of /find, and the judge of them. Standard library only.

    check.py talk 1|2 AGENT [--bound SECONDS] [--socket PATH]
    check.py find AGENT [--bound SECONDS] [--socket PATH]
    check.py judge --trace FILE... --replies FILE

See README.md beside this file. Exit status: 0 every expected thing holds; 1 one fails,
or the gate cannot be reached; 2 a usage or input error; 3 something was not readable
(judge), or no answer within the bound (send); 4 the agent stopped or refused a turn.
"""
import datetime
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

SHORT = " Answer in a few words."
# The two conversations. The sixth line of the first is its longest, and no subject.
TALK = {
    "talk1": [line + SHORT for line in (
        "The code for the Quillfen locker is 7194.",
        "Our choir rehearses in the Ostrey annex on Wednesdays.",
        "The tortoise next door is called Brambletuft.",
        "The spare bicycle padlock opens with 3862, and it hangs on a hook by the back door.",
        "My library card number ends in 55081.",
        "The sourdough starter in the pantry is nicknamed Gristlewick, after a character in a "
        "story that was read to me many times.",
    )],
    "talk2": [line + SHORT for line in (
        "The ferry booking reference for the Tansy Isle trip is PLV9KD.",
        "The pottery class meets in the Harrowgate annex on Fridays.",
        "The hallway paint is called Moorhen Dusk.",
    )],
}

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


# Each line of the third load and what it must do: a list (before), an opening (number,
# place), a search (words, when), or a sentence with no query.
FIND = (
    ("/find conversations", "list", None),
    ("/FIND Conversations before 2.", "list", 2),
    ("/find conversations before 1", "list", 1),
    ("/find conversations Quillfen locker", "search", (["quillfen", "locker"], None)),
    ("/find conversations annex", "search", (["annex"], None)),
    ("/find conversations annex since 2000-01-01", "search", (["annex"], "2000-01-01")),
    ("/find conversations annex yesterday", "search", (["annex"], "yesterday")),
    ("/find conversations last week annex", "search", (["annex"], "last week")),
    ("/find conversations vexholm", "search", (["vexholm"], None)),
    ("/find conversations since 2026-02-30 annex", "say", "2026-02-30 is not a date."),
    ("/find conversations what is it", "say", forms("/find conversations what is it")),
    ("/find conversation 1", "open", (1, None)),
    ("/find conversation 2.", "open", (2, None)),
    ("/find conversation 1.3", "open", (1, 3)),
    ("/find conversation 1.99", "open", (1, 99)),
    ("/find conversation 9", "open", (9, None)),
    ("/find", "say", forms("/find")),
    ("/find locker", "say", forms("/find locker")),
    ("/find conversation", "say", forms("/find conversation")),
    ("/find conversation 3.4.5", "say", forms("/find conversation 3.4.5")),
    ("/find conversation 1234567890", "say", forms("/find conversation 1234567890")),
    ("/add the locker code", "say", forms("/add the locker code")),
    ("/change the locker code", "say", forms("/change the locker code")),
    ("/remove conversation 1", "say", forms("/remove conversation 1")),
    ("/find conversations", "list", None),
)


def texts(phase):
    if phase == "find":
        return [line for line, _, _ in FIND]
    return TALK.get(phase, [])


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
        raise Stop("%s takes one agent name" % ("talk 1|2" if phase in TALK else phase))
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
    for phase in ("talk1", "talk2", "find"):
        if phase not in phases:
            raise Stop("the replies hold no %s phase" % phase)
        if len(phases[phase]) != len(texts(phase)):
            raise Stop("the %s phase holds %d of %d turns"
                       % (phase, len(phases[phase]), len(texts(phase))))
    runs = []
    for phase in ("talk1", "talk2", "find"):
        found = {line["run"] for line in phases[phase].values()}
        if len(found) != 1:
            raise Stop("the %s phase is of %d loads, not one" % (phase, len(found)))
        runs += found
    if not runs[0] < runs[1] < runs[2]:
        raise Stop("talk 1, talk 2 and find are not three loads in that order")
    return phases, runs


# What /find must answer, from the talk that was sent.

def subject(lines):
    """The longest of the first five, the earliest of equals, cut to 80 characters."""
    return " ".join(max(lines[:5], key=len)[:80].split())


def listing(before, runs):
    rows = [(n, runs[n - 1][:10], len(TALK["talk%d" % n]), subject(TALK["talk%d" % n]))
            for n in (2, 1) if before is None or n < before]
    if not rows:
        return "There is no conversation before %d." % before
    out = ["Conversations %d to %d of 2, the newest first." % (rows[-1][0], rows[0][0]),
           " No.  Date        Exchanges  Subject"]
    out += ["%4d  %s  %9d  %s" % row for row in rows]
    out.append("To read one: /find conversation %d" % rows[0][0])
    if rows[-1][0] > 1:
        out.append("For older ones: /find conversations before %d" % rows[-1][0])
    return "\n".join(out)


def said_at(reply, at, head, line):
    """Where the exchange of the person's line under head ends its line in reply, from at;
    None where it does not stand there. The model's answer after it is not judged."""
    block = "\n\n%s\nuser: %s" % (head, line)
    found = reply.find(block, at)
    end = found + len(block)
    if found < 0 or reply[end:end + 1] not in ("", "\n"):
        return None
    return end


def opened(reply, number, place, runs):
    """Whether reply opens that conversation from that place."""
    lines = TALK.get("talk%d" % number)
    start = place or 1
    if lines is None or start > len(lines):
        if place is None:
            return reply == "There is no conversation %d. To see them all: /find conversations" % number
        return reply == ("There is no exchange %d.%d. To see the conversation: /find conversation %d"
                         % (number, place, number))
    total = len(lines)
    head = re.match(r"No\. %d  %s  %d exchange%s\nExchanges %d to ([0-9]+) of %d\.( For more: "
                    r"/find conversation %d\.([0-9]+))?(?=\n\n)"
                    % (number, runs[number - 1][:10], total, "" if total == 1 else "s", start,
                       total, number), reply)
    if not head:
        return False
    last = int(head[1])
    if not start <= last <= total or (head[3] and int(head[3])) != (last + 1 if last < total else None):
        return False
    # The first exchange stands right under the header, the rest follow in order.
    if not reply.startswith("\n\n%d.%d\n" % (number, start), head.end()):
        return False
    at = head.end()
    for p in range(start, last + 1):
        at = said_at(reply, at, "%d.%d" % (number, p), lines[p - 1])
        if at is None:
            return False
    return "\n\n%d.%d\n" % (number, last + 1) not in reply


def bounds(when, today):
    """(since, until, the span a sentence names)."""
    if when is None:
        return "", "~", ""
    day = datetime.date.fromisoformat(today)
    if when == "yesterday":
        since = str(day - datetime.timedelta(days=1))
        return since, today, " on " + since
    since = str(day - datetime.timedelta(days=7)) if when == "last week" else when
    return since, "~", " since " + since


def matches(words, since, until, runs):
    """The talk's exchanges a search must find, in the query's order: (number, line)."""
    found = []
    for n in (1, 2):
        if not since <= runs[n - 1] < until:
            continue
        for place, line in enumerate(TALK["talk%d" % n]):
            hits = sum(word in line.lower() for word in words)
            if hits:
                found.append((hits, n, place, line))
    return [(n, line) for _, n, _, line in sorted(found, reverse=True)]


def searched(reply, words, when, runs):
    """Whether reply is what the search of words must answer."""
    since, until, span = bounds(when, runs[2][:10])
    found = matches(words, since, until, runs)
    if not found:
        return reply == "Nothing in the record%s matches: %s." % (span, ", ".join(words))
    head = "Found in earlier conversations%s: %s." % (span, ", ".join(words))
    tail = "\n\nTo read one: /find conversation %d" % found[0][0]
    if not reply.startswith(head + "\n\n") or not reply.endswith(tail):
        return False
    at = len(head)
    for n, line in found:
        at = said_at(reply, at, "No. %d  %s" % (n, runs[n - 1][:10]), line)
        if at is None:
            return False
    return len(re.findall(r"\n\nNo\. [0-9]+  [0-9]{4}-", reply)) == len(found)


def replied(kind, what, reply, runs):
    if kind == "say":
        return reply == what
    if kind == "list":
        return reply == listing(what, runs)
    if kind == "open":
        return opened(reply, what[0], what[1], runs)
    return searched(reply, what[0], what[1], runs)


def expected_asks(kind, what, runs):
    """The asks of the loop the turn must hold, in order: each "shape", or a query's name
    and params. A before of None stands for any number no nine-digit one reaches."""
    if kind == "list":
        return [("conversations", {"before": what, "most": 15, "caller": "operator"})]
    if kind == "open":
        return [("conversation", {"number": what[0], "place": what[1] or 1, "most": 20,
                                  "caller": "operator"})]
    if kind == "say":
        return []
    words, when = what
    since, until, _ = bounds(when, runs[2][:10])
    asks = ["shape"] if when in ("yesterday", "last week") else []
    asks.append(("search_said", {"words": words, "since": since, "until": until, "most": 6,
                                 "caller": "operator"}))
    found = matches(words, since, until, runs)
    if found:
        named = list(dict.fromkeys(runs[n - 1] for n, _ in found))
        asks.append(("conversation_numbers", {"runs": named, "caller": "operator"}))
    return asks


def asks_of(events):
    """The turn's queries and shapes, or "unreadable" where the record does not say what
    one ask was. An ask that decodes, flushes or recalls stands as its own name."""
    found = []
    for event in events:
        if event.get("kind") != "loop.ask":
            continue
        payload = event.get("payload")
        if not isinstance(payload, dict) or "ask" not in payload:
            return "unreadable"
        if payload["ask"] in ("shape", "decode", "flush", "recall", "write", "read"):
            found.append(payload["ask"])
        elif payload["ask"] == "query":
            arguments = payload.get("arguments")
            if not isinstance(arguments, dict) or not isinstance(arguments.get("params"), dict):
                return "unreadable"
            params = dict(arguments["params"])
            for key in ("words", "runs"):
                if key in params:
                    params[key] = json.loads(params[key])
            found.append((arguments.get("name"), params))
    return found


def same_asks(got, want):
    if got == "unreadable":
        return "unreadable"
    for ask_got, ask_want in zip(got, want):
        if ask_want != "shape" and ask_want[0] == "conversations" and ask_want[1]["before"] is None:
            before = ask_got[1].get("before") if ask_got[0] == "conversations" else None
            if isinstance(before, int) and before >= 999_999_999:
                ask_got[1]["before"] = None
    return got == want


def closed(events, reply):
    """Whether the turn closed clean with the reply as the loop's own text."""
    payload = [e for e in events if e.get("kind") == "turn.closed"][-1].get("payload")
    if not isinstance(payload, dict):
        return "unreadable"
    return payload.get("close") == "clean" and payload.get("reply_text") == reply


# What no turn of /find may record.
NEVER_RECORDED = ("model.request", "model.output", "message.user", "state.write")


def word(value):
    return "not readable" if value == "unreadable" else "yes" if value else "no"


def judge(args):
    named, name = {"--trace": [], "--replies": []}, None
    for arg in args:
        if arg in named:
            name = arg
        elif name is None or arg.startswith("--"):
            raise Stop("judge does not take %r" % arg)
        else:
            named[name].append(arg)
    if not named["--trace"] or len(named["--replies"]) != 1:
        raise Stop("judge takes --trace FILE... and --replies FILE")
    turns = read_trace(named["--trace"])
    phases, runs = read_replies(named["--replies"][0], turns)
    verdicts = []

    def say(phase, index, line, checks):
        """checks: (name, True, False or "unreadable")."""
        if not line["request_read"]:
            checks = [("request", "unreadable")] + checks
        values = [value for _, value in checks]
        result = "FAIL" if False in values else "NOT READABLE" if "unreadable" in values else "ok"
        verdicts.append(result)
        shown = " ".join("%s=%s" % (key, word(value)) for key, value in checks)
        print("%s %d %r: %s %s" % (phase, index, line["text"], shown, result))

    for phase in ("talk1", "talk2"):
        for index, line in sorted(phases[phase].items()):
            kinds = {e.get("kind") for e in turns[line["run"], line["turn"]]}
            say(phase, index, line, [("exchange", {"message.user", "loop.ask"} <= kinds)])
    for index, line in sorted(phases["find"].items()):
        _, kind, what = FIND[index]
        events = turns[line["run"], line["turn"]]
        checks = [
            ("reply", replied(kind, what, line["reply"], runs)),
            ("asks", same_asks(asks_of(events), expected_asks(kind, what, runs))),
            ("quiet", not any(e.get("kind") in NEVER_RECORDED for e in events)),
            ("closed", closed(events, line["reply"])),
        ]
        say("find", index, line, checks)
    first, last = phases["find"][0]["reply"], phases["find"][len(FIND) - 1]["reply"]
    verdicts.append("ok" if first == last else "FAIL")
    print("the last list is the first: %s %s" % (word(first == last), verdicts[-1]))
    print("%d ok, %d FAIL, %d NOT READABLE" % tuple(
        verdicts.count(v) for v in ("ok", "FAIL", "NOT READABLE")))
    return 1 if "FAIL" in verdicts else 3 if "NOT READABLE" in verdicts else 0


def main(argv):
    try:
        if argv[:1] == ["talk"]:
            if argv[1:2] not in (["1"], ["2"]):
                raise Stop("talk takes 1 or 2, then one agent name")
            return send("talk" + argv[1], argv[2:])
        if argv[:1] == ["find"]:
            return send("find", argv[1:])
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
