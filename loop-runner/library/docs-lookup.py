"""The docs lookup loop, an example of the loop library (weaver-coordinator-loop-contract
section 8; docs/crates/weaver-coordinator/Loops/docs-lookup-loop.md): one decode with the
agent's tools, and, where the newest program that decode ran failed, a second decode of
the request with the reply's code, the end of the error, and the documentation of the
names the error holds. The model asks for none of it: the loop reads the tool's result
and searches the docs by the named queries last_tool_result and find_docs, which the
agent's laid schema declares (Loops/docs-lookup-schema.toml).

Its control is docs-lookup-control.py: the same file but this docstring and SHOW_HITS,
so it sends the same asks in the same order and leaves the hits out of the second
decode's message. loop-runner/test_docs_lookup.py holds both to their cases and to each
other, byte for byte."""
import json
import re

# Whether the second decode's message carries the hits: the one line the control changes.
SHOW_HITS = True

# The bounds, in UTF-8 bytes where they are sizes.
CODE_BYTES = 6144
ERROR_BYTES = 1024
HITS_BYTES = 2048
SIGNATURE_BYTES = 600
HITS_MOST = 3
LOOKUPS_MOST = 5
NAME_BYTES = 128

# What a find_docs row must hold for the loop to read it, each a string but aliases,
# which may be null.
COLUMNS = ("name", "package", "version", "signature", "aliases", "body")

# What the coordinator loop writes where the clock killed a call, and before what the
# program had printed.
CLOCK = "the command ran past the clock and was killed"
PARTIAL = "Partial output before the kill:\n"

# The error's shapes, the first that matches taken. Each names by its groups what to look
# up: a module's or a class's member, the function called, or a name alone.
DOTTED = r"[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*"
SHAPES = (
    r"module '(?P<module>[\w.]+)' has no attribute '(?P<member>\w+)'",
    r"'(?P<owner>[\w.]+)' object has no attribute '(?P<member>\w+)'",
    r"type object '(?P<owner>[\w.]+)' has no attribute '(?P<member>\w+)'",
    r"cannot import name '(?P<member>\w+)' from (?:partially initialized module )?'(?P<module>[\w.]+)'",
    r"'\w+' is an invalid keyword argument for (?P<call>[\w.]+)\(\)",
    r"(?<![\w.>])(?P<call>[\w.]+)\(\) (?:got|missing|takes) ",
    r"No module named '(?P<name>[\w.]+)'",
    r"name '(?P<name>\w+)' is not defined",
)
FRAME = r'  File "(?P<path>[^"]{1,1024})", line \d+, in (?P<function>.+)'
FRAME_LINE = r'  File "[^"]+", line \d+'
LIBRARY = r"/lib/python3\.\d+/(?:site-packages/)?(?P<module>[\w./]+)\.py\Z"

PYTHON = ("python", "py", "python3")
# A code fence's opening line. What follows backticks holds no backtick.
FENCE = r"(?P<bar>`{3,}(?!.*`)|~{3,})"

REPLY_HEAD = "\n\nYour last answer was:\n"
RAN_HEAD = "\n\nThe last program you ran failed: "
ERROR_HEAD = " The end of its error output:\n"
NO_ERROR = " It wrote no error output that can be shown."
HITS_HEAD = "\n\nThe documentation of the installed libraries for the names in that error:\n"
CLOSING = "\n\nAnswer the request again, whole and corrected."


def message(role, text):
    return {"role": role, "content": [{"type": "text", "text": text}]}


def opening(seated, text):
    """A context's first delta, as the bare loop writes it."""
    if seated:
        return [message("user", text)]
    return [message("system", ""), message("user", text)]


def cut_to_prefix(board, seated):
    """Flush to the identity prefix: False where it is not confirmed, as the
    bare loop judges it."""
    flushed = board.flush(0)
    if flushed is None or flushed["resident_after"] > flushed["resident_before"]:
        return False
    return (flushed["resident_after"] != 0) == seated


def first_bytes(text, most):
    """The start of text, at most `most` bytes, cut between characters."""
    return text.encode("utf-8")[:most].decode("utf-8", "ignore")


def last_bytes(text, most):
    """The end of text, at most `most` bytes, cut between characters. A lone surrogate,
    which the content's own JSON may escape and no frame may carry, becomes "?"."""
    data = text.encode("utf-8", "replace")
    return data[max(0, len(data) - most):].decode("utf-8", "ignore")


def as_object(text):
    try:
        value = json.loads(text)
    except (ValueError, RecursionError):
        return None
    return value if isinstance(value, dict) else None


def error_text(ran):
    """The program's captured standard error, or "" where it is absent or not text."""
    text = ran.get("stderr")
    return text if isinstance(text, str) else ""


def failure(answer):
    """last_tool_result's answer read as a failed program: (how it ended, its standard
    error), or None where the program succeeded, no program ran, or the answer cannot
    say."""
    if not isinstance(answer, dict) or not answer.get("rows"):
        return None
    content = answer["rows"][0][0]
    if not isinstance(content, str):
        return None
    if content.startswith(CLOCK):
        partial = content.partition(PARTIAL)[2]
        ran = as_object(partial)
        return "it ran past its time limit and was killed.", partial if ran is None else error_text(ran)
    ran = as_object(content)
    if ran is None or not isinstance(ran.get("id"), str) or ("exit" in ran) == ("signal" in ran):
        return None
    word = "exit" if "exit" in ran else "signal"
    if type(ran[word]) is not int:
        return None
    if word == "signal":
        return "it was ended by signal %d." % ran[word], error_text(ran)
    if ran[word] == 0:
        return None
    return "it ended with exit status %d." % ran[word], error_text(ran)


def reply_code(text):
    """The reply's last closed code fence marked as Python, or its last closed one, or the
    whole reply where it holds none. A fence is three or more backticks or tildes, and
    closes at a line of the same character alone, at least as long."""
    marked = plain = mark = None
    held = []
    for line in text.split("\n"):
        if mark is None:
            fence = re.match(FENCE, line)
            if fence:
                bar, mark, held = fence["bar"], line[fence.end("bar"):].strip().lower(), []
        elif line.startswith(bar) and not line.rstrip().strip(bar[0]):
            plain = "\n".join(held)
            marked = plain if mark in PYTHON else marked
            mark = None
        else:
            held.append(line)
    code = text if plain is None else plain if marked is None else marked
    return first_bytes(code, CODE_BYTES).strip("\n")


def traceback_parts(error):
    """The last traceback's exception line, "" where there is none, and its frames in a
    library, outermost first, as (module, function)."""
    lines = error.split("\n")
    marks = [n for n, line in enumerate(lines) if line == "Traceback (most recent call last):"]
    lines = lines[marks[-1]:] if marks else lines
    last = None
    frames = []
    for n, line in enumerate(lines):
        if not re.match(FRAME_LINE, line):
            continue
        last = n
        frame = re.match(FRAME, line)
        library = re.search(LIBRARY, frame["path"]) if frame else None
        if library:
            module = library["module"].replace("/", ".")
            frames.append((module.removesuffix(".__init__"), frame["function"]))
    if last is None:
        return "", []
    for line in lines[last + 1:]:
        if line and not line.startswith(" "):
            return line, frames
    return "", frames


def defines(code, name):
    """Whether the reply's own code defines name, so no library documents it. A definition
    begins its line, so a comment or a sentence that names one is none."""
    return re.search(r"^[ \t]*(?:async[ \t]+)?(?:def|class)[ \t]+%s\b" % re.escape(name), code, re.M) is not None


def named(line, code):
    """What the exception line asks the docs for: (names, the root package it names or
    None), the names in the order to try them. A name the reply's own code defines is no
    library's, and asks for nothing."""
    for shape in SHAPES:
        found = re.search(shape, line, re.ASCII)
        if found:
            break
    else:
        return [], None
    part = found.groupdict()
    if "member" in part:
        owner = part.get("module") or part["owner"]
        if defines(code, owner.rpartition(".")[2]):
            return [], None
        root = owner.partition(".")[0] if "module" in part or "." in owner else None
        return [owner + "." + part["member"], part["member"]], root
    name = part.get("name") or re.sub(r"\.?__(?:init|new)__\Z", "", part["call"])
    owner, _, own = name.rpartition(".")
    if defines(code, owner.rpartition(".")[2] or own):
        return [], None
    root = name.partition(".")[0] if "name" in part and own != name else None
    return ([name] if own == name else [name, own]), root


def term(name):
    """name as one quoted phrase over the names alone. It is held to letters, digits,
    underscores and dots, so nothing in it can leave the quotes."""
    if len(name) > NAME_BYTES or not re.fullmatch(DOTTED, name):
        return None
    return '{name aliases} : "%s"' % name


def lookups(error, code):
    """The searches to try in order, each (the name sought, the MATCH text): the
    exception line's names, a member's own name inside its package before outside it,
    then the innermost and the outermost library frame's function inside its module."""
    line, frames = traceback_parts(error)
    names, root = named(line, code)
    if root is None and frames:
        root = frames[-1][0].partition(".")[0]
    wanted = []
    for name in names:
        if root is not None and "." not in name and name != root:
            wanted.append((name, root))
        wanted.append((name, None))
    public = [frame for frame in frames if not frame[1].startswith(("_", "<"))]
    for module, function in public[-1:] + public[:1]:
        wanted.append((function, module))
    asked = []
    for name, within in wanted:
        search = term(name)
        if search is not None and within is not None:
            inside = term(within)
            search = None if inside is None else search + " AND " + inside
        if search is not None and (name, search) not in asked:
            asked.append((name, search))
    return asked[:LOOKUPS_MOST]


def readable(row):
    """Whether a row holds every one of COLUMNS as the loop reads it."""
    return all(isinstance(row.get(column), str) or (column == "aliases" and row.get(column, "") is None)
               for column in COLUMNS)


def bears(row, name):
    """Whether a row's name, or one of its aliases, is name or ends with it, whole."""
    names = [row["name"]] + (row["aliases"] or "").split(" ")
    return any(one == name or one.endswith("." + name) for one in names)


def search_docs(board, error, code):
    """The first search that answers a row bearing the name it sought gives the hits. A
    search refused, unanswered or without such a row gives none, and the next is tried."""
    for name, search in lookups(error, code):
        answer = board.query("find_docs", {"q": search})
        if not isinstance(answer, dict) or "rows" not in answer:
            continue
        rows = [dict(zip(answer["columns"], row)) for row in answer["rows"]]
        hits = [row for row in rows if readable(row) and bears(row, name)]
        if hits:
            return hits[:HITS_MOST]
    return []


def hits_text(hits):
    """The hits in HITS_BYTES at most, each its name and package, its signature, then the
    start of its text. A hit that needs less than its share leaves the rest to the next."""
    left = HITS_BYTES
    parts = []
    for n, hit in enumerate(hits):
        share = left // (len(hits) - n)
        head = "%s (%s %s)\n%s\n" % (hit["name"], hit["package"], hit["version"],
                                     first_bytes(hit["signature"], SIGNATURE_BYTES))
        part = first_bytes(head + hit["body"], share - 2).rstrip()
        parts.append(part)
        left -= len(part.encode("utf-8")) + 2
    return "\n\n".join(parts)


def second_request(text, code, ended, error, hits):
    """The second decode's one message."""
    tail = last_bytes(error.rstrip(), ERROR_BYTES)
    asked = text + (REPLY_HEAD + code if code else "") + RAN_HEAD + ended
    asked = asked + (ERROR_HEAD + tail if tail else NO_ERROR)
    if hits and SHOW_HITS:
        asked = asked + HITS_HEAD + hits_text(hits)
    return asked + CLOSING


def on_turn(board, text):
    seated = board.seated()
    if not cut_to_prefix(board, seated):
        board.refuse()
        return
    first = board.decode(opening(seated, text))
    if "text" not in first:
        board.end(None)
        return
    reply = {"decode": first["decode"]}
    # A leave that cut the tool round is ending the agent: nothing more is asked of it.
    failed = None if first["cut"] is not None else failure(board.query("last_tool_result", {}))
    if failed is None:
        board.end(reply)
        return
    ended, error = failed
    code = reply_code(first["text"])
    hits = search_docs(board, error, code)
    if not cut_to_prefix(board, seated):
        board.end(reply)
        return
    board.turn(opening(seated, second_request(text, code, ended, error, hits)))
