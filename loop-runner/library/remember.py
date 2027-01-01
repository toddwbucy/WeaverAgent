"""The /remember loop, a loop of the loop library (weaver-coordinator-loop-contract section
8). A line "/remember REST" or "Examine your memory for REST" searches the record of
earlier conversations (query search_said, Loops/remember-schema.toml) and leads the
request with what it finds; where nothing is found, or the search does not run, the pass
ends with a plain sentence and no decode. Every other line is one decode of the request.
Where the context passes three quarters of capacity it is flushed, and the last of this
conversation is read back from the record into the request, as it is where a stop left the
context empty.
crates/weaver-coordinator/tests/recorded_loops.rs holds it to its cases."""
import json
import re

# The command in either form, in ASCII letters of any case, then white space or the end.
COMMAND = r"\s*(?:((?ai:/remember))|(?ai:examine your memory for))(?!\S)"
WHEN = r"(?ai:(yesterday|last week|since ([0-9]{4}-[0-9]{2}-[0-9]{2})))"
# Words that are in nearly every exchange, so a search for them finds everything.
COMMON = """about after again all also am an and any are aren't as at be because been
before being between both but by can can't could couldn't did didn't do does doesn't
doing don't down during each few for from further had hadn't has hasn't have haven't
having he her here hers him his how if in into is isn't it its itself just know let may me
might more most must my myself no nor not now of off on once only or other our ours out
over own please remember same say said shall she should shouldn't so some such tell than that the their
theirs them told then there these they this those through to too under until up us very was
wasn't we were weren't what when where which while who whom why will with won't would
wouldn't you your yours i'm i've i'd i'll you're you've it'll"""
NO_WORDS = "Write what to look for after /remember, for example: /remember when does my dog eat"
NO_DATE = "This conversation's date is not known. Write the date instead: since 2026-12-20."
MARK = "[From the record]"
# What ends a thought in the family's writing. The model may write it with no thought open.
THOUGHT = "</think>"
# The room decides how much is put back. The count is wide because the present turn, and
# every search that found nothing, is a turn that holds no message.
RECALL_TURNS = 40
# The bytes read back where the context's size is not known: few, since what is read back
# may be the message that was refused for its size.
UNSIZED_ROOM = 1500
# Each block's text is one literal, which the runner's grammar asks of a constant.
FOUND = ("[From the record]\nExchanges from earlier conversations, each under the date its "
         "conversation began. If they do not answer the question, say so.")
CLEARED = ("[From the record]\nThe working context was cleared to make room. The last of this "
           "conversation:")
LAST = "[From the record]\nThe last of this conversation:"
LOST = ("[From the record]\nThe working context was cleared to make room, and the conversation "
        "could not be read back.\n\n")


def month_days(year, month):
    if month == 2:
        return 29 if year % 4 == 0 and (year % 100 != 0 or year % 400 == 0) else 28
    return 30 if month in (4, 6, 9, 11) else 31


def calendar(written):
    """(year, month, day) where written begins with a date of the calendar, else None."""
    found = re.match(r"([0-9]{4})-([0-9]{2})-([0-9]{2})", written)
    if not found:
        return None
    year, month, day = int(found[1]), int(found[2]), int(found[3])
    if year < 1 or month < 1 or month > 12 or day < 1 or day > month_days(year, month):
        return None
    return year, month, day


def days_before(date, count):
    year, month, day = date
    for _ in range(count):
        day = day - 1
        if day == 0:
            month = month - 1
            if month == 0:
                year, month = year - 1, 12
            day = month_days(year, month)
    return "%04d-%02d-%02d" % (year, month, day)


def split_when(rest):
    """(the when as matched, or None; rest without it), looked for at the start first."""
    found = re.match(WHEN + r"(?=,|[.:;?!]?(?:\s|\Z))", rest) or re.search(r"(?<!\S)" + WHEN + r"[.?!]?\Z", rest)
    if not found:
        return None, rest
    return found, rest[:found.start()] + rest[found.end():]


def words_of(rest):
    words = []
    for typed in re.findall(r"[^\W_]+(?:['\u2019][^\W_]+)*", rest):
        # One apostrophe: the query reads the curly one in the record as this one too.
        word = typed.lower().replace("\u2019", "'")
        if word.endswith("'s"):
            word = word[:-2]
        if len(word) > 1 and word not in COMMON.split() and word not in words:
            words.append(word)
    # The sort is stable: equal lengths stay in the order typed.
    return [word[:64] for word in sorted(words, key=len, reverse=True)[:5]]


def search(board, rest):
    """(the block of what was found, None), or (None, the sentence that ends the pass)."""
    when, asked = split_when(rest[:-1] if rest.endswith(".") else rest)
    since, until, span = "", "~", ""
    if when and when[2]:
        if calendar(when[2]) is None:
            return None, "%s is not a date." % when[2]
        since = when[2]
        span = " since " + since
    elif when:
        shape = board.shape()
        # The last run is this load's, and its name begins with the day it loaded.
        today = calendar(shape["runs"][-1]["run"]) if shape and shape["runs"] else None
        if today is None:
            return None, NO_DATE
        if when[1].lower() == "yesterday":
            since, until = days_before(today, 1), days_before(today, 0)
            span = " on " + since
        else:
            since = days_before(today, 7)
            span = " since " + since
    words = words_of(asked)
    if not words:
        return None, NO_WORDS
    while True:
        # Unescaped, so five long words stay inside the bound on a query's params.
        found = board.query("search_said", {"words": json.dumps(words, ensure_ascii=False),
                                            "since": since, "until": until, "most": 6,
                                            "caller": "operator"})
        # A search that ran too long may finish with fewer words: one more try.
        if found and found.get("refused") == "interrupted" and len(words) > 2:
            words = words[:2]
            continue
        break
    if found is None or "refused" in found:
        reason = "no answer" if found is None else found["refused"]
        return None, "The search did not run (%s). This does not say that the record holds nothing." % reason
    if not found["rows"]:
        return None, "Nothing in the record%s matches: %s." % (span, ", ".join(words))
    # A query held as a row may carry the operator's own sentence for its rows.
    block = MARK + "\n" + found["frame"] if "frame" in found else FOUND
    for run, _, said in found["rows"]:
        block = block + "\n\n" + run[:10] + "\n" + said
    return block + "\n\n", None


def said_in(content):
    """The text of a recorded message less what a loop read into it, or nothing."""
    try:
        blocks = json.loads(content)
    except (ValueError, RecursionError):
        return ""
    if not isinstance(blocks, list):
        return ""
    texts = [block["text"] for block in blocks
             if isinstance(block, dict) and block.get("type") == "text" and isinstance(block.get("text"), str)]
    # The person's line stands last, so there the mark is the person's own.
    return "\n".join([text for text in texts[:-1] if not text.startswith(MARK)] + texts[-1:])


def cut(text, room):
    """The text's first room bytes at most, never the half of a character."""
    return text.encode("utf-8")[:room].decode("utf-8", "ignore")


def reentry(recalled, room, head, nothing):
    """The last of this conversation as one block under head, the newest kept while there is
    room, or nothing where there is none of it."""
    lines = []
    for event in reversed(recalled or []):
        # A load starts a new conversation: an earlier run's turns stay out.
        if event["run"] != recalled[-1]["run"] or event["kind"] not in ("message.user", "message.assistant"):
            continue
        said = "".join(said_in(value) for key, value in event["pairs"] if key == "content")
        if not said:
            continue
        line = event["kind"][len("message."):] + ": " + said
        # A line after the first is joined by a newline, which takes a byte of the room too.
        size = len(line.encode("utf-8")) + (1 if lines else 0)
        if size > room:
            # Only the newest is cut, so that something of it is read back.
            if not lines and room:
                lines.append(cut(line, room))
            break
        lines.append(line)
        room = room - size
    if not lines:
        return nothing
    return head + "\n" + "\n".join(reversed(lines)) + "\n\n"


def tokens(texts):
    """An estimate, at three bytes a token."""
    return len("".join(texts).encode("utf-8")) // 3 + 1


def fitted(texts, room):
    """The texts, what a search found cut to room bytes, the best rows kept."""
    if len(texts) > 1 and len(texts[0].encode("utf-8")) > room:
        return [cut(texts[0], room) + "\n\n", texts[1]]
    return texts


def answer(board, made):
    """Ends the pass with what the decode made. Where the model closed a thought in its text,
    the person gets what follows the last close: what stands before it was a thought. The
    record and the context keep the whole. A text that was cut, and one with nothing after
    the close, goes as it stands."""
    if not isinstance(made, dict) or "text" not in made:
        board.end(None)
        return
    thought, close, said = made["text"].rpartition(THOUGHT)
    if close and said.strip() and made["finish"] == "completed":
        board.end({"text": said.strip()})
    else:
        board.end({"decode": made["decode"]})


def converse(board, texts):
    """One decode of the user message, the context cleared first where it would not fit, and
    the conversation read back where the context holds none of it."""
    seated = board.seated()
    first = board.first_turn()
    empty = first
    full = None if first else board.fullness()
    if full:
        capacity, resident = full["capacity"], full["resident"]
        texts = fitted(texts, capacity // 4 * 3)
        # Nothing past the prompt: a stop ended an earlier turn between its flush and its
        # decode.
        empty = resident == full["prefix"]
        if not empty and (resident + tokens(texts)) * 4 > capacity * 3:
            flushed = board.flush(0)
            # A flush the harness does not confirm leaves the pass as it was.
            if flushed is not None:
                empty = True
                resident = flushed["resident_after"]
        if empty:
            # What was found and what is read back get a quarter each of what the
            # prompt and the person's line leave. The rest is the reply's.
            left = capacity - resident - tokens(texts[-1:])
            room = max(left, 0) // 4 * 3
            texts = [reentry(board.recall(RECALL_TURNS), room, CLEARED, LOST)] + fitted(texts, room)
    elif not first:
        # No decode of this conversation was answered, so the size is not known. Nothing was
        # cleared either, and where nothing was said yet there is nothing to tell.
        empty = True
        last = reentry(board.recall(RECALL_TURNS), UNSIZED_ROOM, LAST, "")
        texts = ([last] if last else []) + texts
    delta = [{"role": "user", "content": [{"type": "text", "text": text} for text in texts]}]
    # The Granite template's lead where no system message stands, as the bare loop's.
    if empty and not seated:
        delta = [{"role": "system", "content": [{"type": "text", "text": ""}]}] + delta
    answer(board, board.decode(delta))


def on_turn(board, text):
    command = re.match(COMMAND, text)
    if not command:
        converse(board, [text])
        return
    rest = text[command.end():].strip()
    block, ending = search(board, rest)
    if ending is not None:
        board.end({"text": ending})
        return
    # One form of the command, which the query knows and leaves out of later searches.
    form = "/remember " if command[1] else "Examine your memory for "
    converse(board, [block, form + rest])
