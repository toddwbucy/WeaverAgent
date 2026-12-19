#!/usr/bin/env python3
"""The feed's shapes and its chain, per `weaver-admin-operator-contract` section 8.5.

Standard library alone. It shares no type with the service: it reads the bytes the
service sent, as Weaver Web's catcher will, and judges them against the contract's
text.

- `split_line(raw)` takes one feed line's bytes, without its newline, and answers its
  number, its `prev`, its body's name and the body's raw bytes, or raises `Bad` where the
  bytes are not of the contract's form (section 8.5.1: the three members in their order,
  no whitespace between them).
- `check_feed(lines)` walks a run of lines received in order from line 1 and answers
  every fault it finds: a number skipped, a chain broken, a body out of shape, a run's
  lines out of their brackets. An empty answer is a clean feed.
- `classify(raw)` names any line the service sends on a trace connection: a feed line,
  `gone`, `idle` or `refused`.

The chain is checked over the bytes received, never a line parsed and written again
(section 8.5.1, "the bytes are the record").
"""

import hashlib
import json
import re

ZEROS = "0" * 64
HEAD = re.compile(rb'\A\{"n":([1-9][0-9]*),"prev":"([0-9a-f]{64})","([a-z_]+)":')
STARTED = re.compile(r"\A\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ\Z")
HEX16 = re.compile(r"\A[0-9a-f]{16}\Z")
HEX64 = re.compile(r"\A[0-9a-f]{64}\Z")
BODIES = ("feed", "run", "event", "malformed", "gap", "on_full", "end")
REASONS = ("closed", "broken", "stopping")
SETTINGS = ("hold", "mark_gap")


class Bad(ValueError):
    """A line that is not of the contract's form."""


def strict(raw):
    """Parse JSON bytes, refusing a member named twice anywhere in them."""

    def pairs(items):
        seen = {}
        for key, value in items:
            if key in seen:
                raise Bad(f"the member {key!r} is named twice")
            seen[key] = value
        return seen

    def constant(name):
        # NaN and the infinities are Python's, not JSON's (CodeRabbit on #844).
        raise Bad(f"not JSON: {name}")

    try:
        return json.loads(raw, object_pairs_hook=pairs, parse_constant=constant)
    except (UnicodeDecodeError, json.JSONDecodeError) as err:
        raise Bad(f"not JSON: {err}") from None


def digest(raw):
    """A line's hash: the sha256 of its bytes as sent, without its newline."""
    return hashlib.sha256(raw).hexdigest()


def is_int(value):
    return isinstance(value, int) and not isinstance(value, bool)


def split_line(raw):
    """Answer (n, prev, body name, body bytes) for one feed line's bytes."""
    if raw.endswith(b"\n"):
        raise Bad("a line is judged without its newline")
    head = HEAD.match(raw)
    if not head:
        raise Bad("the line does not open with n, prev and one body, in that order")
    if not raw.endswith(b"}"):
        raise Bad("the line does not close its object")
    body = raw[head.end():-1]
    # The whole line parses as one object of exactly three members, so the body's
    # bytes are one JSON value and nothing follows it.
    whole = strict(raw)
    if not isinstance(whole, dict) or len(whole) != 3:
        raise Bad("the line is not one object of three members")
    return int(head.group(1)), head.group(2).decode("ascii"), head.group(3).decode("ascii"), body


def check_body(name, value):
    """Answer the faults of one body's value against section 8.5.1's table."""
    faults = []

    def members(want):
        if not isinstance(value, dict) or sorted(value) != sorted(want):
            faults.append(f"{name} does not have exactly the members {', '.join(want)}")
            return False
        return True

    if name == "feed":
        if members(("agent", "instance")):
            if not isinstance(value["agent"], str) or not value["agent"]:
                faults.append("feed's agent is not a name")
            if not isinstance(value["instance"], str) or not HEX16.match(value["instance"]):
                faults.append("feed's instance is not 16 lowercase hex digits")
    elif name == "run":
        if members(("started", "on_full", "buffer")):
            if not isinstance(value["started"], str) or not STARTED.match(value["started"]):
                faults.append("run's started is not a wall time to the second")
            if value["on_full"] not in SETTINGS:
                faults.append("run's on_full is not hold or mark_gap")
            if not is_int(value["buffer"]) or value["buffer"] < 33554432:
                faults.append("run's buffer is not an integer from 33554432")
    elif name == "event":
        if not isinstance(value, dict):
            faults.append("event is not one JSON object")
    elif name == "malformed":
        if members(("bytes", "sha256")):
            if not is_int(value["bytes"]) or value["bytes"] < 0:
                faults.append("malformed's bytes is not a count")
            if not isinstance(value["sha256"], str) or not HEX64.match(value["sha256"]):
                faults.append("malformed's sha256 is not 64 lowercase hex digits")
    elif name == "gap":
        if members(("lines", "bytes")):
            if not is_int(value["lines"]) or value["lines"] < 1:
                faults.append("gap's lines is not a count from 1")
            if not is_int(value["bytes"]) or value["bytes"] < 0:
                faults.append("gap's bytes is not a count")
    elif name == "on_full":
        if value not in SETTINGS:
            faults.append("on_full is not hold or mark_gap")
    elif name == "end":
        if members(("reason",)) and value["reason"] not in REASONS:
            faults.append("end's reason is not closed, broken or stopping")
    return faults


def check_feed(lines, first=1, prev=None):
    """Answer every fault of a run of feed lines received in order.

    `lines` are the lines' bytes without their newlines, the first numbered `first`.
    Where `first` is 1, its `prev` must be 64 zeros; otherwise `prev` names the hash
    the first line must carry, or None where it is not known (a `from` above 1). Read
    from a later line, whether a run is open is unknown until the first `run` or `end`,
    and no line before it is judged by its brackets.
    """
    faults = []
    want_n, want_prev = first, (ZEROS if first == 1 else prev)
    in_run = False if first == 1 else None
    for at, raw in enumerate(lines):
        where = f"line {want_n}"
        try:
            n, line_prev, name, body = split_line(raw)
        except Bad as err:
            faults.append(f"{where}: {err}")
            want_n, want_prev = want_n + 1, digest(raw)
            continue
        if n != want_n:
            faults.append(f"{where}: numbered {n}")
        if want_prev is not None and line_prev != want_prev:
            faults.append(f"{where}: prev is not the hash of the line before it")
        if name not in BODIES:
            # A body the catcher does not know keeps its place in the chain.
            pass
        else:
            faults += [f"{where}: {f}" for f in check_body(name, strict(body))]
        if name == "feed" and n != 1:
            faults.append(f"{where}: feed stands only as line 1")
        if n == 1 and name != "feed":
            faults.append(f"{where}: line 1 is not feed")
        if name == "run":
            if in_run:
                faults.append(f"{where}: a run opens before the run before it ends")
            in_run = True
        elif name == "end":
            if in_run is False:
                faults.append(f"{where}: an end with no run open")
            in_run = False
        elif name in ("event", "malformed", "gap") and in_run is False:
            faults.append(f"{where}: {name} outside a run")
        want_n, want_prev = n + 1, digest(raw)
    return faults


def event_bytes(raw):
    """The worker's line an `event` carries, byte for byte."""
    _, _, name, body = split_line(raw)
    if name != "event":
        raise Bad(f"the line's body is {name}, not event")
    return body


def classify(raw):
    """Name a line the service sends on a trace connection.

    Answers ("feed", n), ("gone", oldest), ("idle", next), ("refused", word), or
    raises `Bad`.
    """
    if raw.startswith(b'{"n":'):
        return ("feed", split_line(raw)[0])
    value = strict(raw)
    if not isinstance(value, dict) or len(value) != 1:
        raise Bad("not one object of one member")
    (key, body), = value.items()
    if key == "gone" and isinstance(body, dict) and list(body) == ["oldest"] and is_int(body["oldest"]):
        return ("gone", body["oldest"])
    if key == "idle" and isinstance(body, dict) and list(body) == ["next"] and is_int(body["next"]):
        return ("idle", body["next"])
    if key == "refused" and isinstance(body, dict) and isinstance(body.get("word"), str):
        return ("refused", body["word"])
    raise Bad(f"{key} is no line of a trace connection")
