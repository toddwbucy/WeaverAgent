"""weaver_board: the loop's end of the loop seam, per weaver-coordinator-loop-contract
(docs/crates/contracts/ in this repository). Standard library only.

A wire file's on_turn(board, text) asks the harness through the Board it is handed, one
wire at a time or up to four outstanding:

    board.seated()          board.first_turn()       board.fullness(scale=None)
    board.flush(keep, scale=None)  board.recall(last_turns)  board.shape()
    board.decode(delta, sampling=None, adapter=None, scale=None)
    board.consult(name, messages, sampling=None)
    board.write(key, value) board.read(key)
    board.end(reply=None)   board.refuse()
    board.turn(delta, sampling=None, adapter=None, scale=None)

or board.ask(name, **arguments), which sends the ask and gives its tag, and
board.wait(tag), which gives its value. A decode gives a generation, {"decode", "text",
"finish", "resident", "capacity", "cut"}, a halt, {"decode", "halted"}, or {"capped": n}
where the loop asked past the n decodes it may in one turn (section 2.2). end and
refuse end the pass, and each is sent only with no other ask outstanding (the contract's
section 3). end's reply is None (the dialer receives the ended close), {"text": s}, or
{"decode": n} naming a decode of the pass that gave a generation. turn is the loop of one
decode: it decodes, then ends the pass with that decode as its reply, or with none where
the decode halted or was capped. consult asks a further model the declaration names, from
empty: messages is all it is given, no tool is offered or run, and nothing of its answer
is a message. It gives {"text": s, "finish": f}, a halt, {"halted": h}, {"capped": n} where
the loop asked past the n consults of one turn, or {"refused": r}, which leaves the pass
open: "unknown_name", "lost", or the kind of the model's own refusal. write puts a value into state under a key and gives True where the
harness's tee took it, False otherwise; read gives None where the state member did not
answer, {"found": False}, or {"found": True, "value": v}, v the newest value written under
the key, its integers ints and its members in the order they were written.

The board checks each frame before it sends it, with the relay's own rules. A frame that
breaks them raises Mistake and is not sent: the runner refuses that pass, and the seam
stands for the next. Limit is the same for the board's own rules. Refused and Closed are
the harness's side: a frame it sent that breaks the contract, or its end gone. The board
keeps the first it meets as board.broken, and after it sends and waits for nothing. The
runner reads board.broken, not what on_turn raised, so a wire file can neither break the
seam by raising Refused nor keep it by catching one.

The frames are read strictly (the contract's section 2): a member named twice, NaN and
Infinity, and a lone surrogate are refused, by this module's own code, since Python's
json takes each of them. A number that is no integer of 0 to 2^64 - 1 written as digits
(a sign, a fraction or an exponent) is read as a Number, which no member naming an
integer takes. A written value may hold a negative integer: board.read gives each back
as an int, so a loop reads back what it wrote, while ask and wait give the frame as
read, its negative integers Numbers, which a write takes as they are. A frame over
64 KiB crosses as the segment series of section 2.4."""

import json
import math
import re
import socket
import struct
import types

VERSION = "weaver-loop/8"
ENVELOPE = 64 * 1024
TOTAL = 8 * 1024 * 1024
OUTSTANDING = 4
ASKS_PER_PASS = 64
INT_MAX = (1 << 64) - 1
ADAPTER_BYTES = 255
KEY_BYTES = 255
WRITTEN_MIN = -(1 << 63)
WRITTEN_DEPTH = 64
WRITTEN_BOUND = 61440
QUERY_NAME_BYTES = 64
QUERY_PARAMS_BOUND = 4096
PARAMETER_MAX = (1 << 63) - 1
ASKS = ("seated", "first_turn", "fullness", "flush", "recall", "shape", "decode", "consult",
        "write", "read", "query", "change_state", "end")
# Read only, so no wire file can loosen the board's own checks between passes.
ARGUMENTS = types.MappingProxyType({"fullness": ("scale",), "flush": ("keep", "scale"),
                                    "recall": ("last_turns",),
                                    "decode": ("delta", "sampling", "adapter", "scale"),
                                    "consult": ("name", "messages", "sampling"),
                                    "write": ("key", "value"), "read": ("key",),
                                    "query": ("name", "params"),
                                    "change_state": ("name", "values"), "end": ("reply",)})
_NEGATIVE = re.compile(r"-[1-9][0-9]*\Z")


class Refused(Exception):
    """A frame outside the contract. On a frame the harness sent, the seam is broken."""


class Mistake(Exception):
    """A frame the wires would send that breaks the contract, refused before the send.
    The seam is not broken: the runner refuses the pass."""


class Limit(Exception):
    """The wires broke a rule of the loop's own: a fifth outstanding ask, an ask after
    the pass ended, or turn or refuse sent with another ask outstanding."""


class Closed(Exception):
    """The harness's end of the pair closed."""


class Number:
    """A JSON number that is no integer of 0 to 2^64 - 1 written as digits: -0, -1, 1.0,
    1e2, or one past 2^64 - 1. It is no integer wherever the contract names one."""

    def __init__(self, written):
        self.written = written

    def __repr__(self):
        return "Number(%r)" % self.written


def _no_twice(pairs):
    seen = set()
    for key, _ in pairs:
        if key in seen:
            raise Refused("a member named twice in one object: %r" % key)
        seen.add(key)
    return dict(pairs)


def _integer(written):
    # Read from the literal text: json hands "-0" here, where int() would give 0.
    if written.startswith("-"):
        return Number(written)
    value = int(written)
    return value if value <= INT_MAX else Number(written)


def _constant(written):
    raise Refused("NaN or Infinity, which JSON does not have: %s" % written)


def _no_surrogates(value):
    # A walk with its own stack: nesting deeper than the interpreter's recursion limit
    # parses in json and must not raise here.
    stack = [value]
    while stack:
        item = stack.pop()
        if isinstance(item, str):
            if any(0xD800 <= ord(c) <= 0xDFFF for c in item):
                raise Refused("a string holding a lone surrogate")
        elif isinstance(item, dict):
            stack.extend(item.keys())
            stack.extend(item.values())
        elif isinstance(item, list):
            stack.extend(item)


def read_frame(raw):
    """One frame's bytes as a dict, or Refused. A limit of the interpreter's met while
    parsing (RecursionError, MemoryError) is no breach of the frame's, so it is raised as
    it is: read at a caller's depth, a frame the relay sent whole can meet the limit."""
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        raise Refused("a frame that is not UTF-8")
    try:
        value = json.loads(text, object_pairs_hook=_no_twice, parse_int=_integer,
                           parse_float=Number, parse_constant=_constant)
        _no_surrogates(value)
    except ValueError as e:
        raise Refused("a frame that does not parse as JSON: %s" % e)
    if not isinstance(value, dict):
        raise Refused("a frame that is not one JSON object")
    return value


def is_int(value):
    return type(value) is int


def _exactly(frame, names):
    extra = [k for k in frame if k not in names]
    if extra:
        raise Refused("a member outside the %s frame's: %r" % (frame.get("kind"), extra[0]))
    missing = [n for n in names if n not in frame]
    if missing:
        raise Refused("the %s frame lacks its member %r" % (frame.get("kind"), missing[0]))


def _int(frame, name):
    # Read off the wire, a value past the range is already a Number. Built by the wires,
    # an int may be negative or past 2^64 - 1, so the range is checked here too.
    if not (is_int(frame[name]) and 0 <= frame[name] <= INT_MAX):
        raise Refused("the %s frame's %r is no integer of 0 to 2^64 - 1" % (frame["kind"], name))
    return frame[name]


def check_delta(delta):
    """The contract's section 2.2: at least one message of exactly role and content, the
    role system or user, and at least one block of exactly the type text and a string
    text. An empty text is legal."""
    if not isinstance(delta, list) or not delta:
        raise Refused("a delta that is not a list of at least one message")
    for message in delta:
        if not isinstance(message, dict) or set(message) != {"role", "content"}:
            raise Refused("a delta message that is not exactly role and content")
        if message["role"] not in ("system", "user"):
            raise Refused("a delta role other than system or user: %r" % (message["role"],))
        content = message["content"]
        if not isinstance(content, list) or not content:
            raise Refused("a delta message whose content is not a list of at least one block")
        for block in content:
            if not (isinstance(block, dict) and set(block) == {"type", "text"}
                    and block["type"] == "text" and isinstance(block["text"], str)):
                raise Refused("a delta block that is not exactly the type text and a string text")


def check_temperature(value):
    """The contract's section 2: a JSON number written with no sign, read as a double and
    carried as an f32 rounded to nearest, finite and at least 0. Read off the wire, every
    number but an integer of the range is a Number holding its literal text; built by the
    wires, it is an int or a float."""
    if isinstance(value, Number):
        if value.written.startswith("-"):
            raise Refused("a temperature written with a sign")
        double = float(value.written)
    elif type(value) is int:
        if value < 0:
            raise Refused("a temperature written with a sign")
        try:
            double = float(value)
        except OverflowError:
            raise Refused("a temperature past the range once carried")
    elif type(value) is float:
        if math.isnan(value) or math.copysign(1.0, value) < 0:
            raise Refused("a temperature written with a sign")
        double = value
    else:
        raise Refused("a temperature that is no number")
    try:
        # pack rounds to nearest, and refuses a value that rounds past the f32 range.
        carried = struct.unpack("<f", struct.pack("<f", double))[0]
    except OverflowError:
        raise Refused("a temperature past the range once carried")
    if math.isinf(carried):
        raise Refused("a temperature past the range once carried")


def check_sampling(sampling):
    """null, or an object of one or both of temperature and seed (section 2.2)."""
    if sampling is None:
        return
    if not isinstance(sampling, dict) or not sampling or set(sampling) - {"temperature", "seed"}:
        raise Refused("a sampling that is neither null nor an object of one or both of temperature and seed")
    if "temperature" in sampling:
        check_temperature(sampling["temperature"])
    if "seed" in sampling and not (is_int(sampling["seed"]) and 0 <= sampling["seed"] <= INT_MAX):
        raise Refused("a seed that is no integer of 0 to 2^64 - 1")


def check_scale(value):
    """The contract's section 2 (the adapter scale amendment, SCL-1): null, or a JSON number
    read as a double and narrowed to an f32 rounded to nearest. Below 0 is refused, and so
    is a number not finite once narrowed. -0 is 0. Read off the wire, a number is a Number
    holding its literal text, or an int; built by the wires, an int or a float. A bool is
    no number, and a non-finite float is refused rather than sent as null."""
    if value is None:
        return
    if isinstance(value, Number):
        double = float(value.written)
    elif type(value) is int or type(value) is float:
        try:
            double = float(value)
        except OverflowError:
            # An int past every double reads as the infinity of its sign, as
            # a written number past them does, and is refused below.
            double = math.inf if value > 0 else -math.inf
    else:
        raise Refused("a scale that is neither null nor a number")
    if math.isnan(double) or double < 0:
        raise Refused("a scale below 0")
    try:
        carried = struct.unpack("<f", struct.pack("<f", double))[0]
    except OverflowError:
        raise Refused("a scale past the range once carried")
    if math.isinf(carried):
        raise Refused("a scale past the range once carried")


def check_adapter(adapter):
    """null, or a string of 1 to 255 bytes (section 2.2)."""
    if adapter is None:
        return
    if not isinstance(adapter, str) or not 1 <= len(adapter.encode("utf-8", "surrogatepass")) <= ADAPTER_BYTES:
        raise Refused("an adapter that is neither null nor a string of 1 to 255 bytes")


def check_reply(reply):
    """null, exactly {"text": s}, or exactly {"decode": n} (section 2.2). Which decodes
    gave a generation is the pass's, and the board checks it apart."""
    if reply is None:
        return
    if isinstance(reply, dict) and len(reply) == 1:
        if "text" in reply and isinstance(reply["text"], str):
            return
        if "decode" in reply and is_int(reply["decode"]) and 0 <= reply["decode"] <= INT_MAX:
            return
    raise Refused("a reply that is not null, exactly a text string, or exactly a decode")


def check_key(key):
    """A write's or a read's key: a string of 1 to 255 bytes (section 2.2)."""
    if not isinstance(key, str) or not 1 <= len(key.encode("utf-8", "surrogatepass")) <= KEY_BYTES:
        raise Refused("a key that is not a string of 1 to 255 bytes")


def check_query_name(name):
    """A query's name: a string of 1 to 64 bytes (section 2.2). Whether the schema
    declares it is the state member's to judge."""
    if not isinstance(name, str) or not 1 <= len(name.encode("utf-8", "surrogatepass")) <= QUERY_NAME_BYTES:
        raise Refused("a query name that is not a string of 1 to 64 bytes")


def check_query_params(params):
    """A query's params (section 2.2): an object whose members are strings, integers from
    -2^63 to 2^63 - 1, true or false, at most 4,096 bytes in its spelling, the compact one
    encode writes. Whether they are the query's declared ones is the member's to judge."""
    if type(params) is not dict or not all(isinstance(k, str) for k in params):
        raise Refused("query params that are not an object of strings, integers from -2^63 to"
                      " 2^63 - 1, true or false")
    for value in params.values():
        if isinstance(value, str) or type(value) is bool:
            continue
        integer = _written_integer(value)
        if integer is None or not WRITTEN_MIN <= integer <= PARAMETER_MAX:
            raise Refused("query params that are not an object of strings, integers from -2^63"
                          " to 2^63 - 1, true or false")
    _no_surrogates(params)
    if len(encode(exact(params))) > QUERY_PARAMS_BOUND:
        raise Refused("query params whose spelling is past 4,096 bytes")


def check_change(name, values):
    """A change's name, a string of 1 to 64 bytes, and its values (section 2.2): an object
    whose members are strings, integers from -2^63 to 2^63 - 1, true, false or null, at most
    61,440 bytes in its spelling, the compact one encode writes. Whether they are the
    change's own is the state member's to judge."""
    if not isinstance(name, str) or not 1 <= len(name.encode("utf-8", "surrogatepass")) <= QUERY_NAME_BYTES:
        raise Refused("a change's name that is not a string of 1 to 64 bytes")
    if type(values) is not dict or not all(isinstance(k, str) for k in values):
        raise Refused("a change's values that are not an object of strings, integers from -2^63"
                      " to 2^63 - 1, true, false or null")
    for value in values.values():
        if value is None or isinstance(value, str) or type(value) is bool:
            continue
        integer = _written_integer(value)
        if integer is None or not WRITTEN_MIN <= integer <= PARAMETER_MAX:
            raise Refused("a change's values that are not an object of strings, integers from"
                          " -2^63 to 2^63 - 1, true, false or null")
    _no_surrogates(values)
    if len(encode(exact(values))) > WRITTEN_BOUND:
        raise Refused("a change's values whose spelling is past 61,440 bytes")


def _written_integer(item):
    """The int an integer of a written value stands for, or None where it is none. Read
    off the wire, a negative integer is a Number holding its literal text; built by the
    wires, it is an int."""
    if type(item) is int:
        return item
    if isinstance(item, Number) and _NEGATIVE.match(item.written):
        return int(item.written)
    return None


def check_written(value):
    """A written value (section 2.2): objects, arrays, strings, integers from -2^63 to
    2^64 - 1, true, false and null, null never the whole value, no number with a fraction
    or an exponent and no -0, nesting at most 64 levels, and at most 61,440 bytes in its
    spelling, the compact one encode writes. An object's keys are strings, and a tuple is
    no array, since json would write either as something else and the loop would not read
    back what it wrote."""
    if value is None:
        raise Refused("a written value that is null as a whole")
    # A walk with its own stack, as _no_surrogates: (item, the containers it sits in).
    # Children are pushed reversed, so the walk meets them in the order written and
    # names the first break the relay's walk names.
    stack = [(value, 0)]
    while stack:
        item, depth = stack.pop()
        if item is None or type(item) is bool or isinstance(item, str):
            continue
        if type(item) is int or type(item) is float or isinstance(item, Number):
            # A float is the number the relay would read in its spelling, and is named
            # as the relay names that number.
            integer = _written_integer(item)
            if integer is None or not WRITTEN_MIN <= integer <= INT_MAX:
                raise Refused("a written value holding a number with a fraction or an exponent, -0,"
                              " or an integer outside -2^63 to 2^64 - 1")
            continue
        if type(item) is list or type(item) is dict:
            if depth >= WRITTEN_DEPTH:
                raise Refused("a written value whose arrays and objects nest past 64 levels")
            if type(item) is dict:
                if not all(isinstance(k, str) for k in item):
                    raise Refused("a written value with an object key that is no string")
                stack.extend((v, depth + 1) for v in reversed(list(item.values())))
            else:
                stack.extend((v, depth + 1) for v in reversed(item))
            continue
        raise Refused("a written value holding %s, which is no JSON value of the contract's"
                      % type(item).__name__)
    # A lone surrogate is named before the spelling is measured, since encode refuses it.
    _no_surrogates(value)
    if len(encode(exact(value))) > WRITTEN_BOUND:
        raise Refused("a written value whose spelling is past 61,440 bytes")


def exact(value):
    """value with every negative integer read off the wire as a Number given back as its
    int, so a read gives the loop the value it wrote. Nothing else is changed. A walk with
    its own stack, as _no_surrogates, rebuilding each list and object it meets in place."""
    root = [value]
    stack = [(root, 0)]
    while stack:
        container, at = stack.pop()
        item = container[at]
        if isinstance(item, Number):
            integer = _written_integer(item)
            if integer is not None:
                container[at] = integer
        elif type(item) is list:
            copy = list(item)
            container[at] = copy
            stack.extend((copy, i) for i in range(len(copy)))
        elif type(item) is dict:
            copy = dict(item)
            container[at] = copy
            stack.extend((copy, k) for k in copy)
    return root[0]


def check_hello(frame, wires_sha256):
    """The loop's first frame, as the relay reads it."""
    if not isinstance(frame.get("kind"), str):
        raise Refused("a frame with no kind, or a kind that is no string")
    if frame["kind"] != "hello":
        raise Refused("the %s frame came before the hello" % json.dumps(frame["kind"]))
    _exactly(frame, ("kind", "version", "wires_sha256"))
    if frame["version"] != VERSION:
        raise Refused("a hello whose version is not %r" % VERSION)
    if frame["wires_sha256"] != wires_sha256:
        raise Refused("a hello whose digest is not the wire file's")


def check_loop_frame(frame, open_pass):
    """A frame the loop sends inside open_pass, as the relay reads it: the board checks
    each frame it sends, so a wire file's mistake is named here and never breaks the
    seam."""
    kind = frame.get("kind")
    if not isinstance(kind, str):
        raise Refused("a frame with no kind, or a kind that is no string")
    if kind == "refuse":
        _exactly(frame, ("kind", "pass"))
    elif kind == "ask":
        if "ask" not in frame:
            raise Refused("the ask frame lacks its member 'ask'")
        name = frame["ask"]
        if not isinstance(name, str):
            raise Refused("the ask frame's 'ask' is not a string")
        if name not in ASKS:
            raise Refused("an ask outside the closed list: %r" % name)
        _exactly(frame, ("kind", "pass", "tag", "ask") + ARGUMENTS.get(name, ()))
        _int(frame, "tag")
        if name in ("fullness", "flush", "decode"):
            check_scale(frame["scale"])
        if name == "flush":
            _int(frame, "keep")
        elif name == "recall" and frame["last_turns"] is not None:
            _int(frame, "last_turns")
        elif name == "decode":
            check_delta(frame["delta"])
            check_sampling(frame["sampling"])
            check_adapter(frame["adapter"])
        elif name == "consult":
            # Any string: a name the declaration does not hold is the coordinator loop's to answer.
            if not isinstance(frame["name"], str):
                raise Refused("the ask frame's 'name' is not a string")
            check_delta(frame["messages"])
            check_sampling(frame["sampling"])
        elif name == "write":
            check_key(frame["key"])
            check_written(frame["value"])
        elif name == "read":
            check_key(frame["key"])
        elif name == "query":
            check_query_name(frame["name"])
            check_query_params(frame["params"])
        elif name == "change_state":
            check_change(frame["name"], frame["values"])
        elif name == "end":
            check_reply(frame["reply"])
    elif kind == "hello":
        raise Refused("a second hello")
    elif kind in ("pass", "return"):
        raise Refused("the %s frame came from the loop, and only the coordinator sends it" % kind)
    else:
        raise Refused("an unknown kind %r" % kind)
    if _int(frame, "pass") != open_pass:
        raise Refused("a frame naming pass %r, not the open pass %d" % (frame["pass"], open_pass))


# ---- The pair: one message, and the segment series (the contract's section 2.4).

def send_message(sock, data):
    try:
        sent = sock.sendmsg([data])
    except OSError as e:
        # EPIPE or ECONNRESET: the harness's end is gone.
        raise Closed("a send to the harness failed: %s" % e)
    if sent != len(data):
        raise Closed("a send that did not finish")


def send_frame(sock, data):
    """One frame's bytes, as one message or as the segment series."""
    if len(data) <= ENVELOPE:
        send_message(sock, data)
        return
    if len(data) > TOTAL:
        raise Limit("a frame of %d bytes, past the total bound of %d" % (len(data), TOTAL))
    count = -(-len(data) // ENVELOPE)
    send_message(sock, json.dumps({"segments": count, "bytes": len(data)},
                                  separators=(",", ":")).encode("ascii"))
    for start in range(0, len(data), ENVELOPE):
        send_message(sock, data[start:start + ENVELOPE])


def recv_message(sock):
    try:
        data, _, flags, _ = sock.recvmsg(ENVELOPE)
    except OSError as e:
        # A peer that closes with frames unread gives ECONNRESET on this pair.
        raise Closed("a read from the harness failed: %s" % e)
    if flags & socket.MSG_TRUNC:
        raise Refused("a message past the envelope's 64 KiB")
    if not data:
        raise Closed("the harness's end of the pair closed")
    return data


def recv_frame(sock):
    """One frame's bytes, reassembled where it crosses as a segment series."""
    first = recv_message(sock)
    try:
        head = read_frame(first)
    except (Refused, RecursionError, MemoryError):
        # A preamble is two flat integers: a frame that meets a limit is no preamble, and
        # its bytes go back whole to be kept and read again.
        return first
    if "kind" in head:
        return first
    if set(head) != {"segments", "bytes"} or not (is_int(head["segments"]) and is_int(head["bytes"])):
        raise Refused("a frame with no kind that is not a segment preamble")
    total, count = head["bytes"], head["segments"]
    if not (ENVELOPE < total <= TOTAL) or count != -(-total // ENVELOPE):
        raise Refused("a segment preamble that breaks its rules: %r" % head)
    slices = []
    length = 0
    for _ in range(count):
        try:
            piece = recv_message(sock)
        except Closed as e:
            # A close inside a series is no clean end: the frame was begun and not sent.
            raise Refused("the coordinator's end closed inside a segment series: %s" % e)
        slices.append(piece)
        length += len(piece)
        if length > total:
            raise Refused("a series longer than its preamble")
    if length != total:
        raise Refused("a series shorter than its preamble")
    return b"".join(slices)


def encode(frame):
    return json.dumps(frame, ensure_ascii=False, separators=(",", ":"),
                      allow_nan=False).encode("utf-8")


# ---- The board.

class Board:
    """The loop's handle on its end of the pair, through which every wire runs."""

    def __init__(self, sock):
        self._sock = sock
        self._pass = None
        self._ended = True
        self._next_tag = 0
        self._outstanding = []
        self._returned = {}
        self._asked = 0
        self._broken = None
        self._ended_by = None
        # The pass's decodes by tag, each its index in the pass, and the indices that gave
        # a generation: the only decodes a reply may name.
        self._decodes = {}
        self._generated = set()
        # The bytes of a return read and not yet taken: kept before the parse, so a
        # limit of the interpreter's met while parsing loses no frame (act 2, section 9).
        self._kept = None

    def _open(self, number):
        self._pass, self._ended, self._next_tag = number, False, 0
        self._outstanding, self._returned, self._asked = [], {}, 0
        self._ended_by, self._kept = None, None
        self._decodes, self._generated = {}, set()

    @property
    def ended(self):
        return self._ended

    @property
    def ended_by(self):
        """What ended the open pass, "end" or "refuse", or None while it is open."""
        return self._ended_by

    @property
    def broken(self):
        """The harness's breach the board itself met, Refused or Closed, or None."""
        return self._broken

    def _whole(self):
        if self._broken is not None:
            raise Limit("the seam broke: %s" % (self._broken,))

    @property
    def outstanding(self):
        return tuple(self._outstanding)

    def _send(self, frame):
        self._whole()
        # The relay counts every ask of a pass, the end among them, and breaks at the
        # sixty-fifth (the contract's section 3).
        if frame.get("kind") == "ask" and self._asked >= ASKS_PER_PASS:
            raise Mistake("a sixty-fifth ask in one pass")
        try:
            check_loop_frame(frame, self._pass)
            _no_surrogates(frame)
        except Refused as e:
            raise Mistake(str(e)) from None
        if frame.get("ask") == "write":
            # A value read back through ask and wait holds its negative integers as
            # Numbers, which json cannot write: they are sent as the ints they stand for.
            frame = dict(frame, value=exact(frame["value"]))
        elif frame.get("ask") == "query":
            frame = dict(frame, params=exact(frame["params"]))
        elif frame.get("ask") == "change_state":
            frame = dict(frame, values=exact(frame["values"]))
        try:
            send_frame(self._sock, encode(frame))
        except Closed as e:
            self._broken = e
            raise
        if frame["kind"] == "ask":
            self._asked += 1

    def ask(self, name, /, **arguments):
        """Send one ask of the closed list and give its tag. name is positional only, so
        a query's own name member passes as an argument."""
        if self._ended:
            raise Limit("an ask after the pass ended")
        if name == "end":
            raise Limit("end ends the pass: call board.end(reply)")
        if len(self._outstanding) >= OUTSTANDING:
            raise Limit("a fifth outstanding ask: wait for one first")
        own = sorted(set(arguments) & {"kind", "pass", "tag", "ask"})
        if own:
            raise Mistake("the ask's own member %r given as an argument" % own[0])
        tag = self._next_tag
        frame = {"kind": "ask", "pass": self._pass, "tag": tag, "ask": name}
        frame.update(arguments)
        self._send(frame)
        self._next_tag += 1
        self._outstanding.append(tag)
        if name == "decode":
            self._decodes[tag] = len(self._decodes) + 1
        return tag

    def wait(self, tag):
        """The value of an outstanding ask. The harness answers in arrival order, so the
        returns of the asks sent before it are read and kept on the way."""
        return self._wait(tag, False)

    def _settle(self, tag):
        """The runner's wait, at its own depth, as it refuses a pass: a limit of the
        interpreter's met on the kept frame here is the frame's own, and a breach."""
        return self._wait(tag, True)

    def _wait(self, tag, at_rest):
        self._whole()
        while tag not in self._returned:
            if tag not in self._outstanding:
                raise Limit("the tag %r is not outstanding" % (tag,))
            try:
                if self._kept is None:
                    self._kept = recv_frame(self._sock)
                # A MemoryError or RecursionError here leaves the frame kept: the
                # runner's refusal waits again, and reads it whole.
                try:
                    frame = read_frame(self._kept)
                except (RecursionError, MemoryError) as e:
                    if not at_rest:
                        raise
                    raise Refused("a frame that meets the interpreter's limits at the runner's own depth: %s"
                                  % type(e).__name__)
                if frame.get("kind") != "return":
                    raise Refused("a frame of the kind %r inside a pass" % (frame.get("kind"),))
                _exactly(frame, ("kind", "pass", "tag", "value"))
                if _int(frame, "pass") != self._pass or _int(frame, "tag") != self._outstanding[0]:
                    raise Refused("a return for pass %r and tag %r out of order" % (frame["pass"], frame["tag"]))
            except (Refused, Closed) as e:
                self._broken = e
                raise
            self._kept = None
            answered = self._outstanding.pop(0)
            value = frame["value"]
            if answered in self._decodes and isinstance(value, dict) and "text" in value:
                self._generated.add(self._decodes[answered])
            self._returned[answered] = value
        return self._returned.pop(tag)

    def _end(self, frame):
        if self._ended:
            raise Limit("the pass has ended")
        ended_by = "refuse" if frame["kind"] == "refuse" else "end"
        if self._outstanding:
            raise Limit("%s sent with %d asks outstanding" % (ended_by, len(self._outstanding)))
        reply = frame.get("reply")
        if (isinstance(reply, dict) and is_int(reply.get("decode"))
                and reply["decode"] not in self._generated):
            raise Mistake("a reply naming decode %r, which is no generation of the pass" % (reply["decode"],))
        self._send(frame)
        self._ended = True
        self._ended_by = ended_by

    def seated(self):
        return self.wait(self.ask("seated"))

    def first_turn(self):
        return self.wait(self.ask("first_turn"))

    def fullness(self, scale=None):
        """The context at scale: None, the declared scale's, or a number's."""
        return self.wait(self.ask("fullness", scale=scale))

    def flush(self, keep, scale=None):
        return self.wait(self.ask("flush", keep=keep, scale=scale))

    def recall(self, last_turns):
        return self.wait(self.ask("recall", last_turns=last_turns))

    def shape(self):
        return self.wait(self.ask("shape"))

    def decode(self, delta, sampling=None, adapter=None, scale=None):
        """One decode: a generation, a halt, or {"capped": n}, past the n decodes this loop
        may ask in one turn: nothing ran, and the pass stays open for its end. scale None is
        the declared scale."""
        return self.wait(self.ask("decode", delta=delta, sampling=sampling, adapter=adapter,
                                  scale=scale))

    def consult(self, name, messages, sampling=None):
        """Ask the further model the declaration names name, from empty: messages, in the
        form of a decode's delta, is all it is given. Gives {"text": s, "finish": f}, a halt,
        {"halted": h}, {"capped": n} past the pass's consults, or {"refused": r}, the pass
        still open."""
        return self.wait(self.ask("consult", name=name, messages=messages, sampling=sampling))

    def write(self, key, value):
        """Put value into state under key: True where the harness's tee took it, False
        otherwise (the contract's row 8)."""
        return self.wait(self.ask("write", key=key, value=value))

    def read(self, key):
        """The newest value written under key: None where the state member did not
        answer, {"found": False}, or {"found": True, "value": v} (row 9)."""
        return exact(self.wait(self.ask("read", key=key)))

    def query(self, name, params):
        """A named query of the agent's laid schema: None where the state member did not
        answer, {"refused": reason}, or {"columns": [...], "rows": [[...], ...], "more": b}
        (row 10), with "frame", a string, where a row of the agent's queries table holds
        the sentence that hands its rows to the model. The name's and the params' shape is
        checked before the send."""
        return exact(self.wait(self.ask("query", name=name, params=params)))

    def change_state(self, name, values):
        """One row of a declared table added, changed or removed, by an append or a write of
        the agent's laid schema (row 13): {"landed": True}, {"refused": reason} where nothing
        was changed, or None where no answer came in time, so the row may stand. A change
        names every column it takes: one left out is refused, and None empties it. The name's
        and the values' shape is checked before the send."""
        return exact(self.wait(self.ask("change_state", name=name, values=values)))

    def end(self, reply=None):
        """End the pass with its reply, which the harness answers with no return."""
        self._end({"kind": "ask", "pass": self._pass, "tag": self._next_tag, "ask": "end", "reply": reply})
        self._next_tag += 1

    def turn(self, delta, sampling=None, adapter=None, scale=None):
        """The loop of one decode: decode, then end the pass with that decode as its reply,
        or with none where it halted or was capped. Returns nothing, the pass being ended. The relay
        counts the end among a pass's 64 asks, so a turn with room for one ask alone is a
        Mistake before its decode is sent."""
        self._whole()
        if self._outstanding and not self._ended:
            raise Limit("turn sent with %d asks outstanding" % len(self._outstanding))
        if not self._ended and self._asked + 2 > ASKS_PER_PASS:
            raise Mistake("a turn with room for one ask alone: its end would be the sixty-fifth")
        value = self.decode(delta, sampling, adapter, scale)
        if isinstance(value, dict) and "text" in value:
            self.end({"decode": value["decode"]})
        else:
            self.end(None)

    def refuse(self):
        """End the pass with the loop's refusal: its turn closes stopped by the loop."""
        self._end({"kind": "refuse", "pass": self._pass})


def clamp(product):
    """A product saturating at 2^64 - 1, as Rust's saturating_mul does."""
    return min(product, INT_MAX)

