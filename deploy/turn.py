#!/usr/bin/env python3
"""Send one turn to a loaded agent through its gate and print what comes back.

    deploy/turn.py <agent> "<text>"            one turn, answer on stdout
    deploy/turn.py <agent> "<text>" --raw      the answer line as the gate sent it

The gate's inbound shape, as the determinism matrix drives it: dial the agent's
world socket under its coordination root, read from the agent's own admin root
(`<WEAVER_ADMIN_CONFIG or /etc/weaver/admin>/<agent>/coordination-root`, required, as
admin requires it), send one JSON line `{"text": ...}`, read one line back. The gate admits by the dialer's uid, so
this runs as the uid the declaration's `allowed-uids` names. For an agent
`deploy/create-agent.sh` lays that is the box's gate-con account,
`weaver-gatecon`, alone (weaver-gate-world-contract section 1), which reaches
the socket in the gate's door through the agent's gate group, never the agent's
own group, and reads the agent's root, root's
and readable by every uid. That account cannot traverse a checkout in the
operator's home, so the source goes on standard input:

    sudo -n -u weaver-gatecon python3 -I - <agent> "<text>" < deploy/turn.py

An agent whose rule names the operator, as an earlier create-agent.sh laid it,
is driven as the operator with no sudo. It is the smallest client
the loop has; a refusal to connect means the agent is not loaded or the uid is
not admitted, and the record of the turn is the agent's trace, not this
script's output.

**No system prompt passes the gate** (weaver-gate-world-contract section 2, the
operator's ruling of 2026-12-02): every `system` line is refused from every dialer,
and the prompt enters state through admin's `install-state` verb, from a root
shell or admin-con (deploy/HowToDeployANewAgent.md section 4). The `--system` flag that
sent the prompt draft as the seeding turn retired with it, and is refused by name.
"""
import json
import os
import socket
import sys
import time

# The gate's line bound, per weaver-gate-Spec section 4: a line of more than
# this many octets before the delimiter closes the connection unanswered, so a
# request is measured here, as the bytes it will send, and refused with its
# size rather than met as a closed socket. The bound is the organ envelope's
# exact capacity (the operator's rulings of 2026-11-08 and 2026-12-17): the
# line rides the 64 KiB envelope encoded beside the dialer and at most 16 of
# its groups, and 48,894 octets is the largest line whose envelope fits.
LINE_BOUND = 48_894


def read_key(base: str, agent: str, key: str) -> str | None:
    """One key of the agent's root, stripped, or None after naming what refused."""
    path = os.path.join(base, agent, key)
    try:
        with open(path, encoding="utf-8") as f:
            value = f.read().strip()
    except OSError as e:
        print(f"cannot read {path}: {e.strerror or e}", file=sys.stderr)
        return None
    if not value:
        print(f"{path} names no directory", file=sys.stderr)
        return None
    return value


def main() -> int:
    args = sys.argv[1:]
    if "--system" in args:
        print("--system retired: no system prompt passes the gate, and every system line is refused; "
              "the prompt enters state through admin's install-state verb (deploy/HowToDeployANewAgent.md section 4)",
              file=sys.stderr)
        return 2
    if len(args) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    agent = args[0]
    # The name as admin's own check admits it, so it cannot walk the path
    # below out of the base.
    if not agent or not all(c.isascii() and (c.isalnum() or c in "-_") for c in agent):
        print(f"'{agent}' is not an agent name: ASCII letters, digits, - and _", file=sys.stderr)
        return 2
    raw = "--raw" in args[1:]
    base = os.environ.get("WEAVER_ADMIN_CONFIG") or "/etc/weaver/admin"
    request = {"text": args[1]}
    line = json.dumps(request).encode()
    if len(line) > LINE_BOUND:
        print(f"the request line is {len(line)} octets, past the gate's bound of {LINE_BOUND} octets before the "
              f"delimiter (weaver-gate-Spec section 4); shorten it", file=sys.stderr)
        return 1
    # **`coordination-root` is required, so there is no default to fall back
    # to.** Admin refuses every verb on a root without it. A key this user
    # cannot read once fell back to /run, which sent the turn to a gate that is
    # not this agent's and reported none standing (Codex on #45). Absent,
    # unreadable and empty are each named.
    root = read_key(base, agent, "coordination-root")
    if root is None:
        return 1
    # **The gate's door** (weaver-admin-Spec section 6): admin lays
    # weaver.run/<agent>/gate/ in the root-owned run directory, grouped to
    # weaver-<agent>-gate, and the gate binds gate.sock there.
    path = os.path.join(root, "weaver.run", agent, "gate", "gate.sock")
    # No existence check first: the door is the gate group's, and a shell that
    # joined that group after it started cannot see the path it can still be
    # told about. Connect, and read the error.
    started = time.monotonic()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        try:
            s.connect(path)
        except FileNotFoundError:
            print(f"no gate at {path}: is {agent} loaded?", file=sys.stderr)
            return 1
        except PermissionError:
            # **The door turns away a uid outside the gate group** at the
            # connect; the access rule turns away a uid in the group but not
            # in the rule after the accept, as a close (below).
            print(f"refused at {path}: this process does not hold group weaver-{agent}-gate, which the gate's "
                  f"door admits by; the caller of an agent create-agent.sh lays is the box's gate-con "
                  f"account: sudo -n -u weaver-gatecon python3 -I - {agent} \"<text>\" < deploy/turn.py",
                  file=sys.stderr)
            return 1
        try:
            s.sendall(line + b"\n")
            line = s.makefile("r", encoding="utf-8").readline()
        except (BrokenPipeError, ConnectionResetError):
            line = ""
    elapsed = time.monotonic() - started
    if not line:
        print(f"the gate closed without an answer: uid {os.getuid()} may hold the group and not be in the "
              f"declaration's allowed-uids, which the gate refuses by closing", file=sys.stderr)
        return 1
    if raw:
        sys.stdout.write(line)
        return 0
    try:
        answer = json.loads(line)
    except ValueError:
        sys.stdout.write(line)
        return 0
    text_out = answer.get("text") if isinstance(answer, dict) else None
    if text_out is None:
        print(json.dumps(answer, indent=2))
    else:
        print(text_out)
    meta = {k: v for k, v in answer.items() if k != "text"} if isinstance(answer, dict) else {}
    print(f"-- {elapsed:.1f}s  {json.dumps(meta)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
