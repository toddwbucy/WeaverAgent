"""test_carry: carry.py run as it is invoked, against a stub door, and with --member
against the built weaver-state. Standard library only.

    python3 -I -B test_carry.py
    unshare --map-root-user python3 -I -B test_carry.py --member PATH/weaver-state

Exits 1 on a failure."""
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
CARRY = os.path.join(HERE, "carry.py")
ELECTION = {"all_kinds": True, "keys": [{"kind": "message.user", "paths": ["content"]}]}
failed = []


def check(name, ok, detail=""):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else "\n%s" % (detail,)))
    if not ok:
        failed.append(name)


def line(value):
    return json.dumps(value).encode() + b"\n"


def event(n, text="hello", session="replay-1"):
    return {"envelope": {"session": session, "run": "r-1", "turn": "t-1", "sequence": str(n),
                         "kind": "message.user"},
            "pairs": {"content": [{"type": "text", "text": text}]}}


OPENER = line({"session": "replay-1", "election": ELECTION})
SEAL = b"{}\n"
GOOD = OPENER + line(event(1)) + line(event(2)) + SEAL


def run(stream, door, *more):
    return subprocess.run([sys.executable, "-I", "-B", CARRY, door, *more], input=stream,
                          capture_output=True, timeout=120)


class Door:
    """A stub of the member's door: reads to the end, or closes having read `most`."""

    def __init__(self, path, most=None, says=b"", late=0):
        self.got, self.most, self.says = b"", most, says
        self.path = path
        self.stood = threading.Event()
        self.late = threading.Timer(late, self.stand)
        self.late.start()
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def stand(self):
        self.listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.listener.bind(self.path)
        self.listener.listen()
        self.stood.set()

    def serve(self):
        self.stood.wait()
        channel, _ = self.listener.accept()
        while self.most is None or len(self.got) < self.most:
            data = channel.recv(65536 if self.most is None else self.most - len(self.got))
            if not data:
                break
            self.got += data
        if self.says:
            channel.sendall(self.says)
        channel.close()


def stubbed(scratch):
    path = os.path.join(scratch, "preload.sock")

    def carried(name, stream, status, needle, **kw):
        if os.path.exists(path):
            os.unlink(path)
        door = Door(path, **kw)
        done = run(stream, path)
        said = (done.stdout + done.stderr).decode()
        check(name, done.returncode == status and needle in said, "%d %s" % (done.returncode, said))
        return door

    door = carried("a whole preload crosses, byte for byte", GOOD, 0, '"read_by_the_member": 2')
    door.thread.join(5)
    check("the door read the stream", door.got == GOOD)
    carried("a door that stands late is waited for", GOOD, 0, '"read_by_the_member": 2', late=0.5)
    carried("a door that closes at once is not a carry", GOOD, 1, "closed before the end", most=0)
    carried("nor one that closes part way", OPENER + line(event(1, "x" * 4_000_000)) + SEAL, 1,
            "closed before the end", most=1000)
    carried("nor one that answers", GOOD, 1, "never does", says=b"x")

    absent = os.path.join(scratch, "absent.sock")
    done = run(GOOD, absent, "--wait", "0")
    check("no door is said", done.returncode == 1 and b"no member" in done.stderr, done.stderr)
    # The socket an ended run leaves: bound, and no one listens.
    left = os.path.join(scratch, "left.sock")
    ended = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    ended.bind(left)
    ended.close()
    waits = [(path, words, subprocess.Popen(
        [sys.executable, "-I", "-B", CARRY, path, "--wait", "4"], stdin=subprocess.PIPE,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE))
             for path, words in ((absent, "nothing stands at"), (left, "no one listens on"))]
    for path, words, waiting in waits:
        waiting.stdin.write(GOOD)
        waiting.stdin.close()
        waiting.stdin = None
    for path, words, waiting in waits:
        said = waiting.communicate(timeout=60)[1].decode()
        check("a wait for no door is said once, with the door's path: " + words,
              waiting.returncode == 1 and said.count(words) == 1 and path in said
              and "<territory>/state/preload.sock" in said and "after 4 s" in said, said)
    # No door stands for these, so 2 shows that each was judged before any dial.
    for name, stream in (
            ("an empty stream", b""),
            ("a stream with no seal", OPENER + line(event(1))),
            ("a stream cut in a line", GOOD[:-20]),
            ("a stream with no opener", line(event(1)) + line(event(2)) + SEAL),
            ("an opener with no session", line({"session": "", "election": ELECTION})
             + line(event(1)) + SEAL),
            ("an election the member cannot read", line({"session": "replay-1", "election": {}})
             + line(event(1)) + SEAL),
            ("an event of another session", OPENER + line(event(1, session="other")) + SEAL),
            ("a line that is no event", OPENER + line({"kind": "message.user"}) + SEAL),
            ("a seal before the end", OPENER + SEAL + line(event(1)) + SEAL),
            ("a line that is not JSON", OPENER + b"{nope\n" + SEAL),
            ("a preload of nothing", OPENER + SEAL)):
        done = run(stream, absent, "--wait", "0")
        check("%s is refused unsent" % name, done.returncode == 2, done.stderr)


def membered(scratch, binary):
    """The real member under a diagnostic vector, the harness's end held here."""
    def stand(name):
        room = os.path.join(scratch, name)
        os.mkdir(room, 0o700)
        ours, theirs = socket.socketpair()
        ours.settimeout(60)
        door = os.path.join(room, "preload.sock")
        ends = theirs.fileno()
        # Descriptor 3 is the first door and descriptor 4 the save point, here none.
        member = subprocess.Popen(
            ["bash", "-c", 'exec 3<&%d 4<&-; exec "$@"' % ends, "-", binary, room, door],
            pass_fds=(ends,), stderr=open(os.path.join(room, "log"), "wb"))
        theirs.close()
        ours.sendall(OPENER)
        return member, ours, door, room

    def ask(wire, name):
        # The seam's asks carry their number last, with no space (the state contract's
        # section 2). It is the same one each time, so two answers compare byte for byte.
        wire.sendall(b'{"ask":{"%s":{}},"ordinal":1}\n' % name.encode())
        answer = b""
        while not answer.endswith(b"\n"):
            more = wire.recv(1 << 20)
            if not more:
                raise SystemExit("the member closed")
            answer += more
        return answer

    member, wire, door, room = stand("small")
    done = run(GOOD, door)
    check("the member takes a whole preload", done.returncode == 0, done.stderr)
    answer = ask(wire, "replay")
    check("its replay answer holds the events", answer.count(b"hello") == 2, answer[:400])
    done = run(GOOD, door)
    check("and takes it again", done.returncode == 0 and ask(wire, "replay") == answer, done.stderr)
    wire.close()
    check("the member ends with its seam", member.wait(10) == 0)

    member, wire, door, room = stand("large")
    count = 400
    big = OPENER + b"".join(line(event(n, "x" * 100_000)) for n in range(count)) + SEAL
    done = run(big, door)
    log = open(os.path.join(room, "log")).read()
    check("a preload of %d MB crosses" % (len(big) // 1_000_000), done.returncode == 0,
          "%s\n%s" % (done.stderr.decode(), log[-800:]))
    shape = ask(wire, "shape")
    check("and every event of it landed", b'"message.user":%d}' % count in shape, shape[:400])
    wire.close()
    member.wait(10)


with tempfile.TemporaryDirectory(prefix="test-carry.") as made:
    if sys.argv[1:2] == ["--member"] and len(sys.argv) == 3:
        membered(made, os.path.abspath(sys.argv[2]))
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        stubbed(made)
print("%d failed" % len(failed))
sys.exit(1 if failed else 0)
