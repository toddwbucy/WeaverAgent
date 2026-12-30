#!/usr/bin/python3 -I
# A stand-in worker and state member for the replay's root instrument: it
# listens where admin dials, answers each directive with the file laid for it
# and keeps what it was sent. Named weaver-state, it only stands.
import array, json, os, signal, socket, sys

here = os.path.dirname(os.path.abspath(sys.argv[0]))
if os.path.basename(sys.argv[0]) == "weaver-state":
    signal.pause()
path = sys.argv[1]
listener = socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET)
listener.bind(path)
listener.listen(8)
while True:
    peer, _ = listener.accept()
    while True:
        text, control, _, _ = peer.recvmsg(1 << 17, socket.CMSG_SPACE(64))
        if not text:
            break
        asked = json.loads(text)
        kind = asked["payload"]["body"]["kind"]
        if kind == "enter":
            fds = array.array("i")
            for _, _, held in control:
                fds.frombytes(held[: len(held) - len(held) % fds.itemsize])
            asked["descriptors"] = len(fds)
            if asked["payload"]["body"]["payload"].get("replay"):
                with open(here + "/kept/stream", "wb") as kept:
                    size = os.fstat(fds[-1]).st_size
                    kept.write(os.pread(fds[-1], size, 0))
            with open(here + "/kept/enter.json", "w") as kept:
                json.dump(asked, kept)
        with open(here + "/answers/" + kind + ".json") as answer:
            payload = json.load(answer)
        said = {"exchange": asked["exchange"], "position": "close", "payload": payload}
        peer.sendall(json.dumps(said).encode())
        if kind == "leave":
            sys.exit(0)
