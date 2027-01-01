"""test_weaver_board: the board client against weaver-coordinator-loop-contract sections 2 to
4, standard library only. Run as python3 -I -B test_weaver_board.py; exits 1 on the first
run with a failure."""
import importlib.util
import json
import os
import socket
import sys
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("weaver_board", os.path.join(HERE, "weaver_board.py"))
wb = importlib.util.module_from_spec(spec)
sys.modules["weaver_board"] = wb
spec.loader.exec_module(wb)

FRAMES = os.path.join(HERE, "..", "crates", "weaver-coordinator", "tests", "fixtures", "loop-frames.json")
DIGEST = "a" * 64
failed = []
passed = 0


def check(name, ok):
    global passed
    if ok:
        passed += 1
        print("ok   " + name)
    else:
        failed.append(name)
        print("FAIL " + name)


def refused(raw):
    try:
        wb.read_frame(raw)
    except wb.Refused:
        return True
    return False


def raises(kind, f, *args, **kwargs):
    """True where f raises kind. Any other exception is a failed check, not a crash."""
    try:
        f(*args, **kwargs)
    except kind:
        return True
    except Exception as e:
        print("     raised %s: %s" % (type(e).__name__, e))
    return False


def pair():
    a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    a.settimeout(5)
    b.settimeout(5)
    return a, b


def recv_all(sock, timeout=0.3):
    """Every message standing on sock within timeout."""
    sock.settimeout(timeout)
    got = []
    try:
        while True:
            data = sock.recv(2 * wb.ENVELOPE)
            if not data:
                break
            got.append(data)
    except socket.timeout:
        pass
    sock.settimeout(5)
    return got


# 1. The frames file: the board judges each frame as the relay does.
cases = json.load(open(FRAMES))["cases"]


def verdict(case):
    raw = bytes.fromhex(case["bytes_hex"]) if case.get("text") is None else case["text"].encode("utf-8", "surrogatepass")
    try:
        frame = wb.read_frame(raw)
        if case["phase"] == "hello":
            wb.check_hello(frame, DIGEST)
        else:
            wb.check_loop_frame(frame, 1)
    except wb.Refused:
        return "refused"
    return "valid"


wrong = [c["name"] for c in cases if verdict(c) != ("valid" if c["verdict"] == "valid" else "refused")]
check("every frame of the frames file meets its verdict (%d cases; wrong: %s)" % (len(cases), wrong),
      len(cases) >= 80 and not wrong)

# 2. Strict reading, by the board's own code.
check("a member named twice is refused", refused(b'{"kind":"ask","kind":"ask"}'))
check("a member named twice deep inside is refused", refused(b'{"kind":"x","a":[{"b":1,"b":2}]}'))
check("-0 is no integer", type(wb.read_frame(b'{"kind":"x","n":-0}')["n"]) is wb.Number)
check("-1, 1.0, 1e2 and 2^64 are no integers",
      all(type(wb.read_frame(('{"kind":"x","n":%s}' % n).encode())["n"]) is wb.Number
          for n in ("-1", "1.0", "1e2", "18446744073709551616")))
check("2^64 - 1 is an integer", wb.read_frame(b'{"kind":"x","n":18446744073709551615}')["n"] == (1 << 64) - 1)
check("true is no integer", not wb.is_int(wb.read_frame(b'{"kind":"x","n":true}')["n"]))
check("NaN, Infinity and -Infinity are refused",
      all(refused(('{"kind":"x","n":%s}' % n).encode()) for n in ("NaN", "Infinity", "-Infinity")))
check("a lone surrogate is refused, in a value and in a key",
      refused(b'{"kind":"x","t":"\\ud800"}') and refused(b'{"kind":"x","\\udc00":1}'))
check("a surrogate pair is taken", wb.read_frame(b'{"kind":"x","t":"\\ud83d\\ude00"}')["t"] == "\U0001F600")
check("bytes that are not UTF-8 are refused", refused(b'{"kind":"\xff"}'))
check("a list is refused", refused(b'[1]'))
check("nesting past the interpreter's depth raises its limit, and is no Refused: the runner's own reading"
      " decides whether the frame or the caller's depth met it (act 2, section 9, item 1)",
      raises(RecursionError, wb.read_frame, b"[" * 100000))


def judged(raw):
    """True where read_frame returns, refuses, or meets the interpreter's limit in json's
    own scanner, and the surrogate walk raises nothing."""
    try:
        wb.read_frame(raw)
    except wb.Refused:
        pass
    except RecursionError as e:
        tb = e.__traceback__
        while tb.tb_next is not None:
            tb = tb.tb_next
        if tb.tb_frame.f_code.co_name == "_no_surrogates":
            print("     the surrogate walk raised RecursionError")
            return False
    except BaseException as e:
        print("     raised %s" % type(e).__name__)
        return False
    return True


check("balanced nesting of thousands of levels is judged, the surrogate walk raising nothing",
      all(judged(b'{"kind":"x","a":' + b"[" * n + b"]" * n + b"}") for n in (900, 3000, 20000)))

# 3. The segment series (section 2.4).
def sent(data):
    """The messages send_frame puts on the pair for data, read while it sends."""
    a, b = pair()
    worker = threading.Thread(target=wb.send_frame, args=(a, data))
    worker.start()
    got = []
    b.settimeout(1)
    try:
        while True:
            got.append(b.recv(2 * wb.ENVELOPE))
    except socket.timeout:
        pass
    worker.join()
    return got


got = sent(b"x" * wb.ENVELOPE)
check("a frame of exactly 64 KiB is one message", [len(m) for m in got] == [wb.ENVELOPE])
body = b'{"kind":"x","p":"' + b"y" * (2 * wb.ENVELOPE - 19) + b'"}'
check("the fixture is exactly two envelopes", len(body) == 2 * wb.ENVELOPE)
got = sent(body)
check("a frame of exactly two envelopes is a preamble naming two slices, then two slices",
      got[0] == b'{"segments":2,"bytes":131072}' and [len(m) for m in got[1:]] == [wb.ENVELOPE, wb.ENVELOPE])
got = sent(body + b" ")
check("one byte more is three slices", json.loads(got[0]) == {"segments": 3, "bytes": 131073} and len(got) == 4)
a, b = pair()
check("a frame past 8 MiB is not sent", raises(wb.Limit, wb.send_frame, a, b"z" * (wb.TOTAL + 1)) and recv_all(b) == [])
worker = threading.Thread(target=wb.send_frame, args=(a, body))
worker.start()
check("a series reassembles whole", wb.recv_frame(b) == body)
worker.join()


def series_refused(messages, reason=None):
    """True where recv_frame refuses the messages, Refused alone: a reader that waits on
    and meets the sender's close has not refused. Given a reason, only a refusal whose
    text holds it counts."""
    a, b = pair()

    def send():
        try:
            for m in messages:
                a.sendmsg([m])
        except OSError:
            pass
        a.close()

    worker = threading.Thread(target=send)
    worker.start()
    if reason is None:
        result = raises(wb.Refused, wb.recv_frame, b)
    else:
        try:
            wb.recv_frame(b)
            said = "taken"
        except (wb.Refused, wb.Closed) as e:
            said = "%s: %s" % (type(e).__name__, e)
        result = said.startswith("Refused") and reason in said
        if not result:
            print("     %s" % said[:120])
    b.close()
    worker.join()
    return result


check("a preamble with a wrong count is refused",
      series_refused([b'{"segments":3,"bytes":131072}', b"y" * wb.ENVELOPE, b"y" * wb.ENVELOPE]))
check("a preamble under the envelope is refused", series_refused([b'{"segments":1,"bytes":100}', b"y" * 100]))
check("a kindless frame that is no preamble is refused", series_refused([b'{"pass":1}']))
check("a short series is refused", series_refused([b'{"segments":2,"bytes":131072}', b"y" * wb.ENVELOPE]))
check("a series longer than its preamble is refused: the slices sum past its bytes",
      series_refused([b'{"segments":2,"bytes":100000}', b"y" * wb.ENVELOPE, b"y" * wb.ENVELOPE],
                     "a series longer than its preamble"))
check("a series shorter than its preamble is refused: the right count, the slices sum under",
      series_refused([b'{"segments":2,"bytes":100000}', b"y" * wb.ENVELOPE, b"y" * 1000],
                     "a series shorter than its preamble"))
check("a close inside a segment series is Refused, a breach, not the clean end Closed is",
      series_refused([b'{"segments":2,"bytes":131072}', b"y" * wb.ENVELOPE], "closed inside a segment series"))
check("a preamble naming more than 8 MiB is refused",
      series_refused([b'{"segments":129,"bytes":8388609}', b"y" * wb.ENVELOPE],
                     "a segment preamble that breaks its rules"))
a, b = pair()
a.sendmsg([b"q" * (wb.ENVELOPE + 1)])
check("a message past the envelope is refused", raises(wb.Refused, wb.recv_frame, b))


# 4. The board: four outstanding, turn and refuse alone, returns in arrival order.
def opened():
    loop_end, harness = pair()
    board = wb.Board(loop_end)
    board._open(1)
    return board, harness


def frames(harness):
    return [json.loads(m) for m in recv_all(harness)]


def answer(harness, tag, value, pass_=1):
    harness.sendmsg([json.dumps({"kind": "return", "pass": pass_, "tag": tag, "value": value}).encode()])


board, harness = opened()
tags = [board.ask("seated") for _ in range(4)]
check("four asks may be outstanding, tagged 0 to 3", tags == [0, 1, 2, 3] and board.outstanding == (0, 1, 2, 3))
check("a fifth outstanding ask is refused, and nothing is sent", raises(wb.Limit, board.ask, "seated")
      and len(frames(harness)) == 4)
check("turn with four asks outstanding is refused, and nothing is sent",
      raises(wb.Limit, board.turn, [{"role": "user", "content": [{"type": "text", "text": "x"}]}]) and frames(harness) == [])
check("end with asks outstanding is refused, and nothing is sent", raises(wb.Limit, board.end) and frames(harness) == [])
check("refuse with asks outstanding is refused, and nothing is sent", raises(wb.Limit, board.refuse) and frames(harness) == [])
for tag in range(4):
    answer(harness, tag, tag * 10)
check("a later tag's wait reads and keeps the earlier returns", board.wait(2) == 20 and board.outstanding == (3,))
check("the kept returns are given after", board.wait(0) == 0 and board.wait(1) == 10 and board.wait(3) == 30)
check("with nothing outstanding the pass ends by refuse", board.refuse() is None
      and frames(harness) == [{"kind": "refuse", "pass": 1}] and board.ended)
check("an ask after the pass ended is refused", raises(wb.Limit, board.ask, "seated"))

board, harness = opened()
board.ask("seated")
board.ask("seated")
answer(harness, 1, True)
check("a return out of arrival order breaks the seam", raises(wb.Refused, board.wait, 1))
board, harness = opened()
board.ask("seated")
answer(harness, 0, True, pass_=2)
check("a return for another pass breaks the seam", raises(wb.Refused, board.wait, 0))
board, harness = opened()
board.ask("seated")
harness.sendmsg([b'{"kind":"return","pass":1,"tag":0,"value":1,"value":2}'])
check("a return with a member named twice breaks the seam", raises(wb.Refused, board.wait, 0))
board, harness = opened()
board.ask("seated")
harness.sendmsg([b'{"kind":"return","pass":1,"tag":-0,"value":true}'])
check("a return whose tag is -0 breaks the seam", raises(wb.Refused, board.wait, 0))
board, harness = opened()
board.ask("seated")
harness.sendmsg([b'{"kind":"pass","pass":2,"text":"x"}'])
check("a pass frame inside a pass breaks the seam", raises(wb.Refused, board.wait, 0))
board, harness = opened()
board.ask("seated")
harness.close()
check("a closed pair while waiting is Closed", raises(wb.Closed, board.wait, 0))

board, harness = opened()
check("an ask outside the closed list is a Mistake, not sent",
      raises(wb.Mistake, board.ask, "seed") and frames(harness) == [])
check("flush with keep -0 is a Mistake, not sent", raises(wb.Mistake, board.ask, "flush", keep=wb.Number("-0")))
check("flush with keep True is a Mistake, not sent", raises(wb.Mistake, board.ask, "flush", keep=True))
check("recall with no last_turns is a Mistake, not sent", raises(wb.Mistake, board.ask, "recall"))
for name, call in [("flush(-1)", lambda: board.flush(-1)), ("flush(2**64)", lambda: board.flush(1 << 64)),
                   ("recall(-4)", lambda: board.recall(-4)), ("recall(2**64)", lambda: board.recall(1 << 64))]:
    check("%s is a Mistake, not sent: an integer's range is checked before the send" % name,
          raises(wb.Mistake, call) and frames(harness) == [] and board.outstanding == ())
check("an argument named ask is a Mistake, so no decode goes out with an ask outstanding",
      raises(wb.Mistake, board.ask, "seated", ask="decode",
             delta=[{"role": "user", "content": [{"type": "text", "text": "x"}]}]) and frames(harness) == [])
for own in ("kind", "pass", "tag"):
    check("an argument named %s is a Mistake, not sent" % own,
          raises(wb.Mistake, lambda: board.ask("seated", **{own: 0})) and frames(harness) == [])
check("a Mistake leaves the pass open and no tag spent", not board.ended and board.outstanding == ()
      and board.ask("flush", keep=(1 << 64) - 1, scale=None) == 0
      and frames(harness) == [{"kind": "ask", "pass": 1, "tag": 0, "ask": "flush", "keep": (1 << 64) - 1,
                               "scale": None}])
answer(harness, 0, None)
board.wait(0)

full, its_harness = opened()
for n in range(64):
    tag = full.ask("seated")
    answer(its_harness, tag, True)
    full.wait(tag)
sent = len(frames(its_harness))
check("after 64 asks a turn is a Mistake, not sent: the relay counts the decode and the end among the 64",
      sent == 64 and raises(wb.Mistake, full.turn, [{"role": "user", "content": [{"type": "text", "text": "x"}]}])
      and frames(its_harness) == [] and not full.ended)
check("after 64 asks a sixty-fifth ask is a Mistake, not sent", raises(wb.Mistake, full.seated) and frames(its_harness) == [])
full.refuse()
check("after 64 asks the pass may still be refused", frames(its_harness) == [{"kind": "refuse", "pass": 1}] and full.ended)
full._open(2)
check("the count starts again with the next pass",
      not raises(wb.Mistake, full.ask, "seated") and [f["pass"] for f in frames(its_harness)] == [2])

plain, plain_harness = opened()
check("a lone surrogate in a turn's text is a Mistake, not sent",
      raises(wb.Mistake, plain.turn, [{"role": "user", "content": [{"type": "text", "text": chr(0xD800)}]}])
      and frames(plain_harness) == [] and not plain.ended)


torn, torn_harness = opened()
first = torn.ask("seated")
answer(torn_harness, 9, True)
check("a return out of order is Refused, and the board keeps it as broken",
      torn.broken is None and raises(wb.Refused, torn.wait, first) and isinstance(torn.broken, wb.Refused))
frames(torn_harness)
check("after a breach the board sends nothing: an ask and a refuse are each a Limit",
      raises(wb.Limit, torn.ask, "fullness") and raises(wb.Limit, torn.refuse)
      and frames(torn_harness) == [] and not torn.ended)
calm, calm_harness = opened()
check("a Refused raised by a check inside a board method, before any frame is read, is a Mistake and"
      " no breach: the board stays unbroken and serves on",
      raises(wb.Mistake, calm.turn, []) and calm.broken is None and frames(calm_harness) == []
      and not raises(wb.Limit, calm.ask, "seated") and len(frames(calm_harness)) == 1)

# A limit of the interpreter's met while a return parses loses no frame (act 2, section 9, item 1).
real_read = wb.read_frame
kept, kept_harness = opened()
tag = kept.ask("seated")
frames(kept_harness)
answer(kept_harness, tag, True)
calls = []


def limited_once(raw):
    # The first call is recv_frame's look for a preamble. The second is the wait's parse.
    calls.append(raw)
    if len(calls) == 2:
        raise MemoryError()
    return real_read(raw)


wb.read_frame = limited_once
try:
    first_raised = raises(MemoryError, kept.wait, tag)
    again = kept.wait(tag)
finally:
    wb.read_frame = real_read
check("a MemoryError while a return parses is raised as it is, the board unbroken, and the frame kept:"
      " the next wait reads the same bytes and takes the value",
      first_raised and again is True and kept.broken is None and len(calls) == 3 and calls[1] == calls[2])

deep, deep_harness = opened()
tag = deep.ask("seated")
frames(deep_harness)
answer(deep_harness, tag, True)


def always_limited(raw):
    raise RecursionError()


wb.read_frame = always_limited
try:
    in_wires = raises(RecursionError, deep.wait, tag) and deep.broken is None
    at_rest = raises(wb.Refused, deep._settle, tag)
finally:
    wb.read_frame = real_read
check("a limit met in a wire file's wait is raised as a limit, and the same limit met by the runner's"
      " own reading at its depth is the frame's, a breach",
      in_wires and at_rest and isinstance(deep.broken, wb.Refused)
      and "at the runner's own depth" in str(deep.broken))


def _store_argument():
    wb.ARGUMENTS["flush"] = ()


check("the board's argument map is read only", raises(TypeError, _store_argument))
for name, delta in [("the role assistant", [{"role": "assistant", "content": [{"type": "text", "text": "x"}]}]),
                    ("an empty content", [{"role": "user", "content": []}]),
                    ("an empty delta", []),
                    ("a tool block", [{"role": "user", "content": [{"type": "tool_call"}]}])]:
    check("a turn with %s is a Mistake, not sent, the pass still open" % name,
          raises(wb.Mistake, board.turn, delta) and frames(harness) == [] and not board.ended)
GENERATION = {"decode": 1, "text": "t", "finish": "completed", "resident": 3, "capacity": 9, "cut": None}
answer(harness, 1, GENERATION)
board.turn([{"role": "user", "content": [{"type": "text", "text": ""}]}])
sent = frames(harness)
check("a turn with an empty text decodes it and ends the pass naming that decode", board.ended and sent == [
    {"kind": "ask", "pass": 1, "tag": 1, "ask": "decode", "delta": [{"role": "user", "content": [{"type": "text", "text": ""}]}],
     "sampling": None, "adapter": None, "scale": None},
    {"kind": "ask", "pass": 1, "tag": 2, "ask": "end", "reply": {"decode": 1}}])

# A turn passes its scale on to the decode it sends (the adapter scale amendment SCL-1).
board, harness = opened()
answer(harness, 0, GENERATION)
board.turn([{"role": "user", "content": [{"type": "text", "text": "x"}]}], scale=0.5)
sent = frames(harness)
check("a turn at a scale sends it on its decode", board.ended and sent[0]["ask"] == "decode"
      and sent[0]["scale"] == 0.5)

# A further model asked by its name (row 19): the board sends the three arguments and
# gives the return as it came, and refuses a shape fault before the send.
ASKED = [{"role": "user", "content": [{"type": "text", "text": "x"}]}]
board, harness = opened()
for tag, value in enumerate([{"text": "t", "finish": "length"}, {"halted": "unload"},
                             {"capped": 8}, {"refused": "unknown_name"}]):
    answer(harness, tag, value)
    got = board.consult("second", ASKED) if tag else board.consult("second", ASKED, {"seed": 4})
    check("a consult gives %s as it came" % sorted(value), got == value)
sent = frames(harness)
check("a consult is sent with its name, messages and sampling, all three always present",
      sent[0] == {"kind": "ask", "pass": 1, "tag": 0, "ask": "consult", "name": "second", "messages": ASKED,
                  "sampling": {"seed": 4}} and sent[1]["sampling"] is None and not board.ended)
for what, name, messages, sampling in [
        ("no message", "second", [], None),
        ("a message of the assistant", "second",
         [{"role": "assistant", "content": [{"type": "text", "text": "x"}]}], None),
        ("a name that is no string", 7, ASKED, None),
        ("an empty sampling", "second", ASKED, {})]:
    check("a consult of %s is a Mistake, not sent, the pass still open" % what,
          raises(wb.Mistake, board.consult, name, messages, sampling) and frames(harness) == []
          and not board.ended)
check("an answered consult names no decode an end may reply with",
      raises(wb.Mistake, board.end, {"decode": 1}))
check("the board says what consult is for and what it gives",
      all(word in wb.__doc__ for word in ("board.consult(name, messages, sampling=None)", '"refused"',
                                          '"unknown_name"', "no tool is offered or run"))
      and "from empty" in wb.Board.consult.__doc__)

# Version 2's decode, its sampling and adapter, and the end's reply (the contract's section 2.2).
USER = [{"role": "user", "content": [{"type": "text", "text": "x"}]}]
board, harness = opened()
answer(harness, 0, {"decode": 1, "halted": "directive"})
board.turn(USER)
sent = frames(harness)
check("a turn whose decode halted ends the pass with no reply", board.ended and sent[-1] ==
      {"kind": "ask", "pass": 1, "tag": 1, "ask": "end", "reply": None})
# Past the loop's decode cap nothing ran, and the pass stays open for an earlier reply.
board, harness = opened()
answer(harness, 0, {"capped": 1})
board.turn(USER)
check("a turn whose decode was capped ends the pass with no reply", board.ended and frames(harness)[-1] ==
      {"kind": "ask", "pass": 1, "tag": 1, "ask": "end", "reply": None})
board, harness = opened()
answer(harness, 0, GENERATION)
answer(harness, 1, {"capped": 1})
board.decode(USER)
check("a capped decode gives the cap", board.decode(USER) == {"capped": 1})
check("an end naming a capped decode is a Mistake, and one naming the decode before it is sent",
      raises(wb.Mistake, board.end, {"decode": 2}) and board.end({"decode": 1}) is None and board.ended)
board, harness = opened()
for name, sampling in [("an empty object", {}), ("a member besides the two", {"top_p": 1}),
                       ("a list", [1]), ("a temperature of -0.0", {"temperature": -0.0}),
                       ("a negative temperature", {"temperature": -1}),
                       ("a temperature past the f32 range", {"temperature": 1e39}),
                       ("a temperature past every double", {"temperature": 10 ** 400}),
                       ("an infinite temperature", {"temperature": float("inf")}),
                       ("a NaN temperature", {"temperature": float("nan")}),
                       ("a temperature that is a string", {"temperature": "1"}),
                       ("a temperature of True", {"temperature": True}),
                       ("a seed of -1", {"seed": -1}), ("a seed of 2^64", {"seed": 1 << 64}),
                       ("a seed of 1.0", {"seed": 1.0})]:
    check("a decode's sampling of %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.decode, USER, sampling) and frames(harness) == [] and board.outstanding == ())
for name, adapter in [("an empty string", ""), ("256 bytes", "a" * 256), ("128 two-byte characters", "\u00e9" * 128),
                      ("a number", 1)]:
    check("a decode's adapter of %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.decode, USER, None, adapter) and frames(harness) == [])
# Version 4's scale on decode, flush and fullness (the adapter scale amendment, SCL-1).
for name, scale in [("-0.5", -0.5), ("-1", -1), ("past the f32 range", 1e39), ("infinite", float("inf")),
                    ("an int past every double", 10 ** 400), ("a negative int past every double", -10 ** 400),
                    ("NaN", float("nan")), ("True", True), ("a string", "1"), ("a list", [1])]:
    check("a decode's scale of %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.decode, USER, None, None, scale) and frames(harness) == [])
    check("a flush's scale of %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.flush, 0, scale) and frames(harness) == [])
    check("a fullness's scale of %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.fullness, scale) and frames(harness) == [])
tag = board.ask("decode", delta=USER, sampling={"temperature": 0.7, "seed": (1 << 64) - 1}, adapter="a" * 255,
                scale=0.5)
check("a decode of one or both sampling members, a 255-byte adapter and a scale is sent as given",
      frames(harness) == [
    {"kind": "ask", "pass": 1, "tag": 0, "ask": "decode", "delta": USER,
     "sampling": {"temperature": 0.7, "seed": (1 << 64) - 1}, "adapter": "a" * 255, "scale": 0.5}])
answer(harness, tag, {"decode": 1, "halted": "refused"})
board.wait(tag)
for name, reply in [("an empty object", {}), ("a text and a decode", {"text": "a", "decode": 1}),
                    ("a text that is no string", {"text": 1}), ("a decode of -1", {"decode": -1}),
                    ("a bare string", "a")]:
    check("an end replying %s is a Mistake, not sent, the pass still open" % name,
          raises(wb.Mistake, board.end, reply) and frames(harness) == [] and not board.ended)
check("an end naming a decode that halted is a Mistake, not sent",
      raises(wb.Mistake, board.end, {"decode": 1}) and frames(harness) == [] and not board.ended)
check("an end naming no decode of the pass is a Mistake, not sent",
      raises(wb.Mistake, board.end, {"decode": 2}) and frames(harness) == [] and not board.ended)
check("end is not an ask a wire file sends by name", raises(wb.Limit, board.ask, "end", reply=None))
board.end({"text": "the loop's own"})
check("an end replying the loop's own text ends the pass", board.ended and board.ended_by == "end"
      and frames(harness) == [{"kind": "ask", "pass": 1, "tag": 1, "ask": "end", "reply": {"text": "the loop's own"}}])
check("an ask after the end is a Limit", raises(wb.Limit, board.seated))

one, one_harness = opened()
one.ask("seated")
frames(one_harness)
check("turn with one ask outstanding is refused, nothing sent: it ends the pass, as end and refuse do",
      raises(wb.Limit, one.turn, USER) and frames(one_harness) == [] and not one.ended)

room, room_harness = opened()
for n in range(63):
    tag = room.ask("seated")
    answer(room_harness, tag, True)
    room.wait(tag)
frames(room_harness)
check("a turn with room for one ask alone is a Mistake, its decode not sent",
      raises(wb.Mistake, room.turn, USER) and frames(room_harness) == [] and not room.ended)
room.end()
check("the sixty-fourth ask may be the end", room.ended
      and frames(room_harness) == [{"kind": "ask", "pass": 1, "tag": 63, "ask": "end", "reply": None}])

board, harness = opened()
tag = board.ask("recall", last_turns=None)
check("recall with last_turns null sends the member as null",
      frames(harness) == [{"kind": "ask", "pass": 1, "tag": 0, "ask": "recall", "last_turns": None}])
big = [{"kind": "message.user", "run": "r", "turn": None, "sequence": "1", "pairs": [["content", "w" * 200000]]}]
data = json.dumps({"kind": "return", "pass": 1, "tag": tag, "value": big}).encode()
worker = threading.Thread(target=wb.send_frame, args=(harness, data))
worker.start()
check("a return past the envelope reaches the wires whole", board.wait(tag) == big)
worker.join()
text = "v" * 150000


def turn_big():
    board.turn([{"role": "user", "content": [{"type": "text", "text": text}]}])


worker = threading.Thread(target=turn_big)
worker.start()
received = wb.read_frame(wb.recv_frame(harness))
answer(harness, received["tag"], {"decode": 1, "halted": "unload"})
worker.join()
check("a decode past the envelope crosses to the harness as a series, whole",
      received["delta"][0]["content"][0]["text"] == text and board.ended)

check("clamp saturates at 2^64 - 1 as Rust's saturating_mul does",
      wb.clamp((1 << 62) * 5) == (1 << 64) - 1 and wb.clamp(12) == 12)

# 5. The write and the read (the contract's rows 8 and 9).
board, harness = opened()
value = {"b": -5, "a": [(1 << 64) - 1, -(1 << 63), None, "\u0001\u00e9"], "z": {"y": True}}
tag = board.ask("write", key="k", value=value)
sent = recv_all(harness)
check("a write is sent compactly, its members in the order written and its integers exact",
      sent == ['{"kind":"ask","pass":1,"tag":0,"ask":"write","key":"k","value":{"b":-5,"a":[18446744073709551615,-9223372036854775808,null,"\\u0001\u00e9"],"z":{"y":true}}}'.encode()])
answer(harness, tag, True)
check("a write gives what the harness returned", board.wait(tag) is True)
harness.sendmsg([b'{"kind":"return","pass":1,"tag":1,"value":{"found":true,"value":{"z":1,"a":[-5,-9223372036854775808,18446744073709551615]}}}'])
got = board.read("k")
check("a read gives the value with its integers ints and its members in the order written",
      got == {"found": True, "value": {"z": 1, "a": [-5, -(1 << 63), (1 << 64) - 1]}}
      and list(got["value"]) == ["z", "a"] and all(type(n) is int for n in got["value"]["a"]))
check("the read was sent with its key alone",
      [json.loads(m) for m in recv_all(harness)] == [{"kind": "ask", "pass": 1, "tag": 1, "ask": "read", "key": "k"}])
answer(harness, 2, None)
check("a read the member did not answer gives None", board.read("k") is None)
recv_all(harness)
answer(harness, 3, {"found": False})
check("a read of a key never written gives found False", board.read("never") == {"found": False})
recv_all(harness)
check("a value read back writes again as it was read",
      board.ask("write", key="k", value=got["value"]) == 4
      and recv_all(harness) == [b'{"kind":"ask","pass":1,"tag":4,"ask":"write","key":"k","value":{"z":1,"a":[-5,-9223372036854775808,18446744073709551615]}}'])
answer(harness, 4, False)
board.wait(4)

# 5a. The query (the contract's row 10).
board, harness = opened()
harness.sendmsg([b'{"kind":"return","pass":1,"tag":0,"value":{"columns":["value"],"rows":[[{"b":-5,"a":2}]],"more":false}}'])
got = board.query("entry", {"key": "k", "low": -(1 << 63), "on": True})
check("a query gives the rows with their integers ints and their members in the order served",
      got == {"columns": ["value"], "rows": [[{"b": -5, "a": 2}]], "more": False}
      and list(got["rows"][0][0]) == ["b", "a"] and type(got["rows"][0][0]["b"]) is int)
check("the query was sent with its name and its params alone, compactly",
      recv_all(harness) == [b'{"kind":"ask","pass":1,"tag":0,"ask":"query","name":"entry","params":{"key":"k","low":-9223372036854775808,"on":true}}'])
answer(harness, 1, {"refused": "unknown-query"})
check("a refused query gives the refusal", board.query("nothing", {}) == {"refused": "unknown-query"})
recv_all(harness)
answer(harness, 2, None)
check("a query the member did not answer gives None", board.query("entry", {"key": "k"}) is None)
recv_all(harness)
answer(harness, 3, {"landed": True})
check("a change gives what came of it",
      board.change_state("change_working", {"place": "bag", "amount": -(1 << 63), "value": None}) == {"landed": True})
check("the change was sent with its name and its values alone, compactly",
      recv_all(harness)[-1] == b'{"kind":"ask","pass":1,"tag":3,"ask":"change_state","name":"change_working","values":{"place":"bag","amount":-9223372036854775808,"value":null}}')
for name, change, values in [
        ("an empty name", "", {}), ("a name of 65 bytes", "n" * 65, {}), ("a list for its values", "w", []),
        ("a value that is a list", "w", {"note": ["a"]}), ("a value with a fraction", "w", {"n": 1.5}),
        ("an integer past 2^63 - 1", "w", {"n": 1 << 63}),
        ("values past the bound", "w", {"note": "x" * wb.WRITTEN_BOUND})]:
    check("a change with %s is a Mistake before the send" % name,
          raises(wb.Mistake, board.change_state, change, values) and recv_all(harness) == [])

for name, query, params in [
        ("an empty name", "", {}), ("a name of 65 bytes", "n" * 65, {}),
        ("params that are a list", "q", []), ("a null parameter", "q", {"k": None}),
        ("a nested parameter", "q", {"k": {"a": 1}}), ("a float parameter", "q", {"k": 1.0}),
        ("an integer past 2^63 - 1", "q", {"k": 1 << 63}),
        ("params of 4,097 bytes", "q", {"k": "x" * 4089})]:
    check("a query with %s is a Mistake before the send" % name,
          raises(wb.Mistake, board.query, query, params) and recv_all(harness) == [])

board, harness = opened()
deep = 1
for _ in range(64):
    deep = [deep]
for name, key, value in [
        ("an empty key", "", 1), ("a key of 256 bytes", "k" * 256, 1), ("a key of 128 two-byte characters", "\u00e9" * 128, 1),
        ("a key that is no string", 1, 1), ("None as the whole value", "k", None), ("a float", "k", 1.0),
        ("a float inside", "k", [1, 2.5]), ("-0.0", "k", -0.0), ("2^64", "k", 1 << 64), ("-2^63 - 1", "k", -(1 << 63) - 1),
        ("a tuple", "k", (1, 2)), ("an object key that is no string", "k", {1: "a"}), ("a set", "k", {1}),
        ("nesting 65 levels", "k", [deep]), ("a value of 61,441 bytes", "k", "x" * 61439),
        ("a Number read as -0", "k", wb.Number("-0")), ("a Number read as 1e2", "k", [wb.Number("1e2")])]:
    check("a write with %s is a Mistake, not sent" % name,
          raises(wb.Mistake, board.ask, "write", key=key, value=value) and recv_all(harness) == [])
check("a read with an empty key is a Mistake, not sent", raises(wb.Mistake, board.ask, "read", key="") and recv_all(harness) == [])
check("a read with a value beside its key is a Mistake, not sent",
      raises(wb.Mistake, board.ask, "read", key="k", value=1) and recv_all(harness) == [])
check("nesting 64 levels, a key of 255 bytes and a value of 61,440 bytes are each sent",
      board.ask("write", key="k" * 255, value=deep) == 0 and board.ask("write", key="k", value="x" * 61438) == 1
      and len(recv_all(harness)) == 2)

board, harness = opened()
harness.sendmsg([b'{"kind":"return","pass":1,"tag":0,"value":{"found":true,"value":{"n":[-5,-9223372036854775808]}}}'])
asked = board.wait(board.ask("read", key="k"))["value"]
check("a value read back through ask and wait writes again as it was read, its Numbers sent as ints",
      isinstance(asked["n"][0], wb.Number) and recv_all(harness) and board.ask("write", key="k", value=asked) == 1
      and recv_all(harness) == [b'{"kind":"ask","pass":1,"tag":1,"ask":"write","key":"k","value":{"n":[-5,-9223372036854775808]}}'])
answer(harness, 1, True)
board.wait(1)
check("a written value holding a lone surrogate is the board's Mistake naming it",
      raises(wb.Mistake, board.write, "k", ["\ud800"]) and recv_all(harness) == [])
try:
    board.write("k", ["\ud800"])
except wb.Mistake as e:
    named = str(e)
check("its reason is the surrogate's", named == "a string holding a lone surrogate")
very = 1
for _ in range(5000):
    very = [very]
check("a written value nested 5,000 deep is a Mistake naming the nesting, not a RecursionError",
      raises(wb.Mistake, board.write, "k", very) and recv_all(harness) == [])
try:
    wb.check_written([1.5, [very]])
except wb.Refused as e:
    first = str(e)
check("of two breaks in one written value, the board names the first in the order written, as the relay does",
      first.startswith("a written value holding a number"))
try:
    wb.check_written({"a": [very], "b": 1.5})
except wb.Refused as e:
    first = str(e)
check("and in an object as well", first.startswith("a written value whose arrays and objects nest"))

print("== %d passed, %d failed" % (passed, len(failed)))
sys.exit(1 if failed else 0)
