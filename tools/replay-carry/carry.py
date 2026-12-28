#!/usr/bin/env python3
"""Carries a preload to the state member of a diagnostic load. Standard library only.

    weaver-analysis preload RECORD - --diagnostic ... | carry.py DOOR [--wait SECONDS]

DOOR is the member's socket, <territory>/state/preload.sock. See README.md beside this
file.
Exit status: 0 the member read the whole stream; 1 it could not be reached, or closed
before the end; 2 a usage error, or a stream that is not one whole preload. Nothing is
sent on 2.
"""
import argparse
import json
import socket
import sys
import time

STALL = 60  # seconds with nothing read by the member
QUIET = 3  # seconds a door is waited for before that is said


class Stop(Exception):
    def __init__(self, text, status):
        super().__init__(text)
        self.status = status


def elects(election):
    """Whether the member can read this election: `all_kinds`, and `keys` of a kind and its
    paths."""
    return (isinstance(election, dict) and isinstance(election.get("all_kinds"), bool)
            and isinstance(election.get("keys"), list)
            and all(isinstance(key, dict) and isinstance(key.get("kind"), str)
                    and isinstance(key.get("paths"), list) for key in election["keys"]))


def distillate(frame, session):
    """Whether a line has the form the member lands, and is of the opener's session."""
    envelope = frame.get("envelope")
    return (isinstance(envelope, dict) and envelope.get("session") == session
            and all(isinstance(envelope.get(k), str) for k in ("run", "sequence", "kind"))
            and isinstance(frame.get("pairs"), dict))


def judged(stream):
    """The session and the count of distillates of one whole preload: an opener, the
    distillates and the seal (weaver-analysis-state-contract section 2). The member drops
    a line it cannot read and says nothing back, so each is read here first."""
    if not stream.endswith(b"\n"):
        raise Stop("the stream ends inside a line, so the preload died", 2)
    frames = []
    for number, line in enumerate(stream[:-1].split(b"\n"), 1):
        try:
            frame = json.loads(line)
        except ValueError:
            frame = None
        if not isinstance(frame, dict):
            raise Stop("line %d is not a JSON object" % number, 2)
        frames.append(frame)
    opener = frames[0]
    session = opener.get("session")
    if not isinstance(session, str) or not session or not elects(opener.get("election")):
        raise Stop("the first line is no opener with a session and an election", 2)
    if frames[-1] != {}:
        raise Stop("the last line is not the seal, so the preload died", 2)
    if {} in frames[:-1]:
        raise Stop("a seal stands before the end", 2)
    if len(frames) < 3:
        raise Stop("the preload holds no event", 2)
    for number, frame in enumerate(frames[1:-1], 2):
        if not distillate(frame, session):
            raise Stop("line %d is no event of the session %r" % (number, session), 2)
    return session, len(frames) - 2


def dialed(path, wait):
    """A connection, tried again while the load has not stood the door yet."""
    began = time.monotonic()
    until = began + wait
    said = False
    while True:
        channel = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            channel.connect(path)
            return channel
        except (FileNotFoundError, ConnectionRefusedError) as e:
            channel.close()
            if time.monotonic() >= until:
                raise Stop("no member at the door after %d s: %s" % (wait, e), 1)
            if not said and time.monotonic() >= began + QUIET:
                said = True
                stands = ("nothing stands at" if isinstance(e, FileNotFoundError)
                          else "a socket that no one listens on stands at")
                print("carry.py: %s %s. Waiting %d s in all. A replay's door is "
                      "<territory>/state/preload.sock" % (stands, path, wait),
                      file=sys.stderr, flush=True)
            time.sleep(0.1)


def carry(path, stream, wait):
    channel = dialed(path, wait)
    channel.settimeout(STALL)
    try:
        rest = memoryview(stream)
        while rest:
            rest = rest[channel.send(rest[:1 << 20]):]
        # The member closes once it has read to the end. A close with bytes unread is a
        # reset, so a clean end here means that it read them all.
        channel.shutdown(socket.SHUT_WR)
        if channel.recv(1):
            raise Stop("the door answered, and a state member never does", 1)
    except TimeoutError:
        raise Stop("the member read nothing for %d s" % STALL, 1)
    except (BrokenPipeError, ConnectionResetError) as e:
        raise Stop("the member closed before the end (%s): it takes root alone, and says why "
                   "in the agent's worker.log" % e.strerror, 1)
    finally:
        channel.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0], allow_abbrev=False)
    parser.add_argument("door")
    parser.add_argument("--wait", type=int, default=120, metavar="SECONDS",
                        help="how long to wait for the load to stand the door (120)")
    named = parser.parse_args()
    stream = sys.stdin.buffer.read()
    try:
        session, count = judged(stream)
        carry(named.door, stream, named.wait)
    except (Stop, OSError) as e:
        print("carry.py: %s" % e, file=sys.stderr)
        return getattr(e, "status", 1)
    print(json.dumps({"read_by_the_member": count, "session": session, "bytes": len(stream)}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
