#!/usr/bin/env python3
"""The prompt's trial on the run machine (act 5): admin-con's four version 4 asks
against the standing service, then the load's record of what it seated.

    sudo -u weaver-admincon python3 -I -c "$(cat deploy/prompt-trial.py)" service AGENT < PROMPT
    sudo python3 -I deploy/prompt-trial.py seated TRACE SHA256

`service` runs as the connector's account, the one uid the service admits
(weaver-admin-operator-contract section 8.1), with the agent unloaded and its
loop laid, under an operator's rule. It reads
the prompt on standard input, and the script passes as `-c` text, since the
connector's account need not read the checkout. In order, each step stopping
the trial where it fails:

  1. the grants name the six lines it runs, and `loop` finds a loop laid,
     before anything changes: an agent made before version 4 holds no
     `seed`, `read-prompt` or `list-save-points` line and is recreated, an
     observer's rule holds no `seed`, and a seed on an agent with no loop
     would publish a save point its load then refuses;
  2. `install_prompt` runs `seed`, answered `prompt_seeded` naming this
     prompt's sha256 and byte count: **the first check**, that `seed` lets go
     of its run lock before the leave waits for it (weaver-admin-Spec section
     4, step 6), since a kept lock answers the leave's refusal after the
     after-left bound instead;
  3. `prompt` sends the frame of the same bytes, naming the seed's save point;
  4. `save_points` lists that save point last, holding the prompt, loadable;
  5. `restore_named` names it again while the agent is down, and `prompt`
     still names the same sha256;
  6. the verb `load` is answered, the agent left loaded.

`seated` runs as root after step 6, on a file of the record: the latest
load's identity recall must name the sha256 alone in `seated`
(weaver-trace-Spec section 3). The record streams to the weaver-admin service
and on to Weaver Web, and no agent writes a trace file, so `seated` stands
unused until Weaver Web exports a run record. Every line goes to standard output; tee it to
a file from the first run. Exit 0 is a pass, 1 a failed step, 2 a usage error.
"""
import hashlib
import json
import socket
import sys
import time

SOCKET = "/run/weaver-admin.sock"
WAIT = 600.0
PRINCIPAL = {"kind": "server"}
NEEDED = ("seed", "read-prompt", "list-save-points", "restore", "read-loop", "load")


class Failed(Exception):
    pass


def say(text):
    print(text, flush=True)


class Control:
    """One control connection at version 4, read a line at a time."""

    def __init__(self, path, agent):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(WAIT)
        self.sock.connect(path)
        self.buf = b""
        self.send({"weaver_admin": {"version": 4, "purpose": "control", "agent": agent}})
        opened = self.value()
        if opened.get("open", {}).get("version") != 4:
            raise Failed(f"the service did not open version 4: {opened}")

    def send(self, value, after=b""):
        self.sock.sendall(json.dumps(value, separators=(",", ":")).encode() + b"\n" + after)

    def line(self):
        while b"\n" not in self.buf:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise Failed("the service closed the connection")
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return line

    def value(self):
        return json.loads(self.line())

    def bytes(self, n):
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise Failed("the service closed the connection inside a frame")
            self.buf += chunk
        got, self.buf = self.buf[:n], self.buf[n:]
        return got

    def run(self, value, after=b""):
        """An ask that starts a run: `started`, then its final line, which is
        returned with the seconds the run took. A refusal before `started` is
        a failure naming its word."""
        asked = time.monotonic()
        self.send(value, after)
        first = self.value()
        if "started" not in first:
            raise Failed(f"refused before any run: {first}")
        return self.value(), time.monotonic() - asked


def ran_answer(final, verb):
    ran = final.get("ran")
    if not isinstance(ran, dict) or ran.get("verb") != verb or not isinstance(ran.get("answer"), dict):
        raise Failed(f"{verb} did not end in ran: {final}")
    if ran.get("exit_code") != 0:
        raise Failed(f"{verb} refused at exit {ran.get('exit_code')}: {ran.get('answer')}; "
                     f"its standard error: {ran.get('stderr', '').strip()}")
    return ran["answer"]


def read_prompt(c, sha, save_point, step):
    final, _ = c.run({"prompt": {"principal": PRINCIPAL}})
    frame = final.get("prompt")
    if not isinstance(frame, dict) or not isinstance(frame.get("length"), int):
        raise Failed(f"{step}: prompt sent no frame: {final}")
    body = c.bytes(frame["length"])
    if frame.get("sha256") != sha or hashlib.sha256(body).hexdigest() != sha:
        raise Failed(f"{step}: prompt names {frame.get('sha256')}, not {sha}")
    if frame.get("save_point") != save_point:
        raise Failed(f"{step}: prompt names the save point {frame.get('save_point')}, not {save_point}")
    say(f"PASS {step}: prompt sends the {len(body)} bytes of {sha}, from {save_point}")


def service(agent, prompt, path):
    sha = hashlib.sha256(prompt).hexdigest()
    say(f"trial: agent {agent}, prompt of {len(prompt)} bytes, sha256 {sha}")
    c = Control(path, agent)
    c.send({"grants": {}})
    answered = c.value()
    if "grants" not in answered:
        raise Failed(f"1: the grants were not read: {answered}")
    granted = answered["grants"].get("verbs", [])
    missing = [line for line in NEEDED if line not in granted]
    if missing:
        why = "an agent made before version 4 holds no seed, read-prompt or list-save-points " \
              "line, and is recreated"
        if "read-prompt" in granted and "seed" not in granted:
            why = "an observer's rule never grants seed: the trial needs an operator's rule"
        raise Failed(f"1: the grants lack {', '.join(missing)} ({granted}); {why}")
    final, _ = c.run({"loop": {"principal": PRINCIPAL}})
    laid = final.get("loop")
    if not isinstance(laid, dict) or not isinstance(laid.get("length"), int):
        raise Failed(f"1: no loop is laid, so the load would refuse after the seed: {final}")
    c.bytes(laid["length"])
    say(f"PASS 1: the grants name {', '.join(NEEDED)}, and a loop is laid")
    final, took = c.run({"install_prompt": {"length": len(prompt), "sha256": sha,
                                            "principal": PRINCIPAL}}, prompt)
    seeded = ran_answer(final, "seed")
    if seeded.get("kind") != "prompt_seeded" or seeded.get("sha256") != sha \
            or seeded.get("bytes") != len(prompt) or not isinstance(seeded.get("save_point"), str):
        raise Failed(f"2: seed answered {seeded}")
    save_point = seeded["save_point"]
    say(f"PASS 2: seed answered prompt_seeded in {took:.1f} s, its run lock let go before "
        f"the leave, the save point {save_point}")
    read_prompt(c, sha, save_point, "3")
    listing = ran_answer(c.run({"save_points": {"principal": PRINCIPAL}})[0], "list-save-points")
    lines = listing.get("lines") or []
    last = lines[-1] if isinstance(lines, list) and lines and isinstance(lines[-1], dict) else {}
    if last.get("name") != save_point or last.get("prompt") != sha or last.get("loadable") is not True:
        raise Failed(f"4: the listing's last line is {last}")
    say(f"PASS 4: save_points lists {save_point} last of {len(lines)}, holding the prompt, loadable")
    named = ran_answer(c.run({"restore_named": {"save_point": save_point,
                                                "principal": PRINCIPAL}})[0], "restore")
    if named.get("kind") != "restore_named":
        raise Failed(f"5: restore answered {named}")
    say(f"PASS 5: restore_named answered, now {named.get('name')}")
    read_prompt(c, sha, named.get("name"), "5")
    loaded = ran_answer(c.run({"verb": {"verb": "load", "principal": PRINCIPAL}})[0], "load")
    say(f"PASS 6: load answered {json.dumps(loaded, separators=(',', ':'))}")
    say(f"next, as a reader of the trace: python3 -I deploy/prompt-trial.py seated <trace> {sha}")


def seated(trace, sha):
    """The trace read once, a line at a time, holding only what the latest
    load's first identity recall seated, so a long trace costs no memory."""
    loaded, found = False, None
    with open(trace, "rb") as f:
        for raw in f:
            try:
                e = json.loads(raw)
            except ValueError:
                continue
            if not isinstance(e, dict):
                continue
            if e.get("kind") == "load":
                loaded, found = True, None
                continue
            payload = e.get("payload")
            ask = payload.get("ask") if isinstance(payload, dict) else None
            if loaded and found is None and e.get("kind") == "recall" \
                    and isinstance(ask, dict) and ask.get("verb") == "identity":
                found = [payload.get("seated")]
    if not loaded:
        raise Failed("the trace holds no load event")
    if found is None:
        raise Failed("the latest load has no identity recall in the trace")
    if found[0] != [sha]:
        raise Failed(f"the latest load's identity recall seated {found[0]}, not [{sha}]")
    say(f"PASS seated: the latest load's identity recall seated {sha} alone")


def main(argv):
    try:
        if len(argv) in (2, 3) and argv[0] == "service":
            prompt = sys.stdin.buffer.read()
            if not prompt:
                say("no prompt on standard input")
                return 2
            service(argv[1], prompt, argv[2] if len(argv) == 3 else SOCKET)
        elif len(argv) == 3 and argv[0] == "seated":
            seated(argv[1], argv[2])
        else:
            say(__doc__.strip().splitlines()[3].strip())
            say(__doc__.strip().splitlines()[4].strip())
            return 2
    except (Failed, OSError, ValueError, KeyError, TypeError, AttributeError) as e:
        say(f"FAIL {e}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
