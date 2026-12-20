#!/usr/bin/env python3
"""The turn driver: one turn through a loaded agent's gate, as Weaver Web's gate-con,
per `weaver-gate-world-contract` sections 1 and 2.

Standard library alone, sharing no type with the gate.

- **The gate's door** is `<coordination root>/weaver.run/<agent>/gate/gate.sock`, the
  root read from the agent's admin root (`coordination-root`), as `deploy/turn.py`
  reads it.
- **The dialer is gate-con**, `weaver-gatecon`, with every group it is in: the door
  admits by the agent's gate group, and the gate by the declaration's `allowed-uids`.
  The connection is made by `live.dial_as`'s child, so the gate's `SO_PEERCRED` reads
  gate-con while the row reads and writes as root.
- **One line in and one line out**: `{"text":...}`, compact, at most `LINE_BOUND`
  bytes before its newline, and one answer line.
- **The stub SPU sets a turn's sizes** from its text (`tools/spu-stub`): `size:<n>`
  for the emission, which reaches the gate inside a 64 KiB envelope and so stays small,
  and `request:<n>` for `model.request`'s pad, which grows the trace's line and never
  reaches the gate.
"""

import json
import os


GATE_CON = "weaver-gatecon"
# The gate's line bound (weaver-gate-Spec section 4), as deploy/turn.py holds it.
LINE_BOUND = 48_894
# An emission that still fits the answer's envelope with room to spare.
EMISSION_MAX = 32_768
# The stub's budget for the emission and the pad together.
STUB_BUDGET = 8_126_464


def gate_path(agent, base=None):
    import live
    root = live.admin_key(agent, "coordination-root", base or live.ADMIN_ROOT)
    if not root:
        raise ValueError(f"{agent}'s coordination-root names no directory")
    return os.path.join(root, "weaver.run", agent, "gate", "gate.sock")


def text(emission=None, request=None, tag=""):
    """A turn's text naming the stub's sizes. Refused where the emission would not fit
    the answer's envelope or the two pass the stub's budget."""
    parts = [tag] if tag else []
    if emission is not None:
        if not 0 <= emission <= EMISSION_MAX:
            raise ValueError(f"an emission of {emission} bytes does not fit the answer")
        parts.append(f"size:{emission}")
    if request is not None:
        if not 0 <= request <= STUB_BUDGET - (emission or 64):
            raise ValueError(f"a pad of {request} bytes passes the stub's budget")
        parts.append(f"request:{request}")
    return " ".join(parts)


def line(text_):
    """The turn's line, with its newline; refused past the gate's bound."""
    data = json.dumps({"text": text_}, separators=(",", ":")).encode()
    if len(data) > LINE_BOUND:
        raise ValueError(f"a turn of {len(data)} bytes passes the gate's {LINE_BOUND}")
    return data + b"\n"


def answer(raw):
    """The gate's answer line: its object, which carries `text` where the turn was
    answered. Raises ValueError where it is no object."""
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError(f"the gate's answer is no object: {raw[:200]!r}")
    return value


class Turns:
    """Turns through one agent's gate, each on its own connection, every byte kept by
    the row's recorder."""

    def __init__(self, row, agent, who=None, path=None):
        import live
        self.row = row
        self.who = who or live.ids_of(GATE_CON, groups=True)
        self.path = path or gate_path(agent)
        self.count = 0

    def send(self, text_, timeout=120):
        """One turn: answers the gate's answer object. A turn the gate closed
        unanswered fails the row."""
        conn = self.row.dial(self.who, "gate", self.path)
        conn.send(line(text_))
        raw = conn.line(timeout=timeout)
        conn.close()
        self.row.assertIsNotNone(raw, f"{conn.label}: the gate closed without an answer")
        self.count += 1
        return answer(raw)

    def turn(self, emission=None, request=None, timeout=120):
        """A turn tagged with its count, so no two turns of a row carry the same text."""
        got = self.send(text(emission, request, tag=f"turn-{self.count + 1}"), timeout)
        self.row.assertIn("text", got, f"the turn was not answered: {got}")
        return got
