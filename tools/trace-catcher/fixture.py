#!/usr/bin/env python3
"""The contract test's fixtures: what a row sent and received, in order, as ndjson.

Standard library alone. A fixture is `fixtures/<ID>-<name>.ndjson`, one file per row:

- **line 1, the header**: `{"row":"E01","name":"from_1_replays_then_live",
  "clauses":"1132-1139, 1450","instance":"<16 hex>","kernel":"<release>",
  "stand_ins":{...}}`: the instance as the service sent it, or null where the row
  opened no connection; the test machine's kernel release (`uname -r`), since it may
  differ from the appliance's; and each stand-in file present at its place on the
  machine (`standins.py`) with its sha256 as hashed there when the rows began, or `{}`
  where none was;
- **every other line, one step**: `{"t_ms":<ms since the row began>,"conn":"c1",
  "dir":<dir>, ...}`, where `dir` is `send` or `recv` for one line's bytes (its newline
  included where it had one), `connect`, `shut` (the row shut its writing side), `eof`
  or `close` for a connection's events, or `note` for the row's own remark
  (`"text":...`).

**A line's bytes** are kept as `segments`, a list in order: `{"b64":...}` for bytes kept
whole, and `{"pattern":<length>,"phase":<0 to 15>}` for a run of the stub SPU's pattern,
`PATTERN` repeated, of at least `RUN_MIN` bytes. `len` and `sha256` name the whole line,
so a reader regenerates it and proves it. So a line of 8 MiB that the stub generated
keeps a few hundred bytes in git, and a line of any other kind keeps all its bytes.

No host name, path or account goes in a fixture: the agent is the row's own name
(`cta1`), and nothing in the format carries the machine. **The machine's ids are stood
in when the fixture is written** (`stand_in_ids`): every JSON member named `uid`, `pid`
or `gid`, or ending `_uid`, `-pid` and the like, singular or plural, `groups` (a peer's
supplementary gids, as `PeerIdentity` carries them) and `constituents`, carries
`"<uid>"`, `"<pid>"` or `"<gid>"` in place of each number, in the lines' bytes and in
the notes. A line's `len` and `sha256` name its bytes as written, and a final
note says the ids were stood in, since a line that carried one no longer hashes to the
next line's `prev`. The row's own checks judged the bytes as received.
"""

import base64
import hashlib
import json
import re
import time

PATTERN = b"0123456789abcdef"
RUN_MIN = 4096
DIRS = ("send", "recv", "connect", "shut", "eof", "close", "note")


class FixtureError(ValueError):
    """A fixture that does not regenerate what it names."""


def pattern(length, phase=0):
    """The stub SPU's bytes: byte i is PATTERN[(phase + i) % 16]."""
    reps = (phase + length) // len(PATTERN) + 1
    return (PATTERN * reps)[phase:phase + length]


def encode(data):
    """Answer the segments that keep `data`, its pattern runs by length."""
    segments, at, kept = [], 0, 0
    size = len(data)
    while at < size:
        phase = PATTERN.find(data[at:at + 1])
        if phase < 0:
            at += 1
            continue
        end = at
        # Extend the run while each byte is the pattern's next one: a block at a time,
        # then byte by byte inside the block that differs. **The block starts at 16
        # bytes and doubles with each match, up to 64 KiB** (CodeRabbit on #844), so
        # a byte that starts no run costs a short compare, not a 64 KiB pattern.
        step = 16
        while end < size:
            block = data[end:end + step]
            want = pattern(len(block), (phase + end - at) % len(PATTERN))
            if block == want:
                end += len(block)
                step = min(step * 2, 65536)
                continue
            for got, exp in zip(block, want):
                if got != exp:
                    break
                end += 1
            break
        if end - at >= RUN_MIN:
            if kept < at:
                segments.append({"b64": base64.b64encode(data[kept:at]).decode("ascii")})
            segments.append({"pattern": end - at, "phase": phase})
            kept = end
        at = max(end, at + 1)
    if kept < size or not segments:
        segments.append({"b64": base64.b64encode(data[kept:]).decode("ascii")})
    return segments


def decode(segments):
    """Regenerate the bytes a list of segments keeps."""
    out = []
    for seg in segments:
        if set(seg) == {"b64"}:
            out.append(base64.b64decode(seg["b64"], validate=True))
        elif set(seg) == {"pattern", "phase"}:
            out.append(pattern(seg["pattern"], seg["phase"]))
        else:
            raise FixtureError(f"a segment of members {sorted(seg)}")
    return b"".join(out)


class Recorder:
    """Keeps one row's steps in order, and writes them as the row's fixture."""

    def __init__(self, row, name, clauses, clock=time.monotonic):
        self.header = {"row": row, "name": name, "clauses": clauses, "instance": None,
                       "kernel": None, "stand_ins": {}}
        self.steps = []
        self._clock = clock
        self._start = clock()

    def _ms(self):
        return int(round((self._clock() - self._start) * 1000))

    def bytes(self, conn, direction, data):
        if direction not in ("send", "recv"):
            raise ValueError(direction)
        self.steps.append({"t_ms": self._ms(), "conn": conn, "dir": direction,
                           "len": len(data), "sha256": hashlib.sha256(data).hexdigest(),
                           "segments": encode(data)})

    def event(self, conn, direction):
        if direction not in ("connect", "shut", "eof", "close"):
            raise ValueError(direction)
        self.steps.append({"t_ms": self._ms(), "conn": conn, "dir": direction})

    def note(self, text):
        self.steps.append({"t_ms": self._ms(), "conn": None, "dir": "note", "text": text})

    def text(self):
        steps = [stand_in_step(step) for step in self.steps]
        if steps != self.steps:
            steps.append({"t_ms": self._ms(), "conn": None, "dir": "note",
                          "text": STOOD_IN})
        lines = [self.header] + steps
        return "".join(json.dumps(x, separators=(",", ":"), ensure_ascii=True) + "\n"
                       for x in lines)

    def write(self, path):
        with open(path, "w", encoding="ascii") as out:
            out.write(self.text())


# A member that names one of the machine's ids, and its number or list of numbers.
IDS = re.compile(rb'"((?:[a-z]+[_-])*(?:(uid|pid|gid)s?|groups)|constituents)":(\s*)'
                 rb'(\[[0-9,\s]*\]|[0-9]+)')
STOOD_IN = ("the machine's uids, pids and gids are stood in as <uid>, <pid> and <gid>; "
            "a line that carried one does not hash to the next line's prev")


def stand_in_ids(data):
    """`data` with each id member's numbers stood in (bytes in, bytes out)."""

    def one(match):
        key, kind, space, value = match.groups()
        kind = kind or (b"gid" if key.endswith(b"groups") else b"pid")
        mark = b'"<' + kind + b'>"'
        if value.startswith(b"["):
            count = len([v for v in value[1:-1].split(b",") if v.strip()])
            value = b"[" + b",".join([mark] * count) + b"]"
        else:
            value = mark
        return b'"' + key + b'":' + space + value

    return IDS.sub(one, data)


def stand_in_step(step):
    """One step as written: its bytes or its note with the ids stood in."""
    if step["dir"] == "note":
        text = stand_in_ids(step["text"].encode("utf-8")).decode("utf-8")
        return step if text == step["text"] else dict(step, text=text)
    if step["dir"] not in ("send", "recv"):
        return step
    data = decode(step["segments"])
    stood = stand_in_ids(data)
    if stood == data:
        return step
    return dict(step, len=len(stood), sha256=hashlib.sha256(stood).hexdigest(),
                segments=encode(stood))


def read(text):
    """Answer (header, steps) of a fixture's text, each step's bytes regenerated and
    proven against its length and sha256."""
    lines = [json.loads(x) for x in text.splitlines() if x]
    if not lines:
        raise FixtureError("an empty fixture")
    header, steps = lines[0], lines[1:]
    if sorted(header) != ["clauses", "instance", "kernel", "name", "row", "stand_ins"]:
        raise FixtureError("the header does not have exactly row, name, clauses, instance, "
                           "kernel, stand_ins")
    if not isinstance(header["stand_ins"], dict):
        raise FixtureError("the header's stand_ins is not an object")
    for at, step in enumerate(steps, start=2):
        if step.get("dir") not in DIRS:
            raise FixtureError(f"line {at}: dir {step.get('dir')!r}")
        if step["dir"] in ("send", "recv"):
            data = decode(step["segments"])
            if len(data) != step["len"] or hashlib.sha256(data).hexdigest() != step["sha256"]:
                raise FixtureError(f"line {at}: the segments do not regenerate the line named")
            step["data"] = data
    return header, steps
