"""The loop of the Chat template, which is the /remember loop of the loop library
(weaver-coordinator-loop-contract section 8). A line "/remember REST" or "Examine your
memory for REST" searches the record of earlier conversations (query search_said,
queries.toml) and leads the request with what it finds; where nothing is found, or the
search does not run, the pass ends with a plain sentence and no decode. Every other line
is one decode of the request. Where the context passes three quarters of capacity it is
flushed, and the last of this conversation is read back from the record into the
request, as it is where a stop left the context empty. The lines "/find", "/add",
"/change" and "/remove" list, open and search the earlier conversations, and keep the
notes and the working data, in the loop's own words, with no decode.
crates/weaver-coordinator/tests/recorded_loops.rs holds it to its cases."""
import json
import re

# The command in either form, in ASCII letters of any case, then white space or the end.
COMMAND = r"\s*(?:((?ai:/remember))|(?ai:examine your memory for))(?!\S)"
# These end at any mark of punctuation too, so "/add: a thing" is no line for the model.
LINE = r"\s*(?ai:/(find|add|change|remove))(?=[\s.,:;!?]|\Z)"
MARKS = ".,:;!?"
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
# The forms of each verb, for a line that is not understood.
FIND_FORMS = ("/find conversations\n/find conversations before 9\n/find conversations locker code\n"
              "/find conversation 3\n/find conversation 3.15\n/find notes\n/find notes before 30\n"
              "/find notes locker code\n/find note 7\n/find working\n/find working inventory\n")
ADD_FORMS = "/add note The locker code is 7194.\n/add working inventory, lamp, 2, brass\n"
CHANGE_FORMS = "/change note 7 The locker code is 7195.\n/change working inventory, lamp, 3\n"
REMOVE_FORMS = "/remove note 7\n/remove working inventory, lamp\n"
KEPT = ("What is written is kept at the next save, which is at the unload. "
        "A crash before that loses it.")
NOTES = "look into the notes"
WORKING = "look into the working data"
TOO_LONG = "A place and a name are at most 200 characters each."
# The bytes of exchanges one opening shows, beyond the first.
SHOWN_ROOM = 12000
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


def unrun(found, what="search"):
    """The sentence for a query that did not run, or None."""
    if found is None or "refused" in found:
        reason = "no answer" if found is None else found["refused"]
        return ("The %s did not run (%s). This does not say that the record holds nothing."
                % (what, reason))
    return None


def too_slow(found, words):
    """Whether a search ran too long and may finish with fewer words: one more try."""
    return bool(found) and found.get("refused") == "interrupted" and len(words) > 2


def looked(board, asked):
    """(search_said's answer, the words asked, the span, None) where something was found, else
    (None, None, None, the sentence that ends the pass)."""
    when, asked = split_when(asked)
    since, until, span = "", "~", ""
    if when and when[2]:
        if calendar(when[2]) is None:
            return None, None, None, "%s is not a date." % when[2]
        since = when[2]
        span = " since " + since
    elif when:
        shape = board.shape()
        # The last run is this load's, and its name begins with the day it loaded.
        today = calendar(shape["runs"][-1]["run"]) if shape and shape["runs"] else None
        if today is None:
            return None, None, None, NO_DATE
        if when[1].lower() == "yesterday":
            since, until = days_before(today, 1), days_before(today, 0)
            span = " on " + since
        else:
            since = days_before(today, 7)
            span = " since " + since
    words = words_of(asked)
    if not words:
        return None, None, None, NO_WORDS
    while True:
        # Unescaped, so five long words stay inside the bound on a query's params.
        found = board.query("search_said", {"words": json.dumps(words, ensure_ascii=False),
                                            "since": since, "until": until, "most": 6,
                                            "caller": "operator"})
        if not too_slow(found, words):
            break
        words = words[:2]
    if unrun(found):
        return None, None, None, unrun(found)
    if not found["rows"]:
        return None, None, None, "Nothing in the record%s matches: %s." % (span, ", ".join(words))
    return found, words, span, None


def search(board, rest):
    """(the block of what was found, None), or (None, the sentence that ends the pass)."""
    found, _, _, ending = looked(board, rest[:-1] if rest.endswith(".") else rest)
    if ending is not None:
        return None, ending
    # A query held as a row may carry the operator's own sentence for its rows.
    block = MARK + "\n" + found["frame"] if "frame" in found else FOUND
    for run, _, said in found["rows"]:
        block = block + "\n\n" + run[:10] + "\n" + said
    return block + "\n\n", None


def gate_input(verb, noun):
    """The row for a verb and a noun, in the columns of the schema's gate_input table, or None."""
    # verb, noun_kind, action_kind, action, receives. A function, as a constant holds no rows.
    # "write" names one of the schema's writes, and is this loop's own word: the table has none.
    rows = (("find", "conversations", "named-query", "conversations", "rest"),
            ("find", "conversation", "named-query", "conversation", "rest"),
            ("find", "notes", "named-query", "notes", "rest"),
            ("find", "note", "named-query", "note", "rest"),
            ("find", "working", "named-query", "working_places", "rest"),
            ("add", "note", "append", "add_note", "rest"),
            ("change", "note", "write", "change_note", "rest"),
            ("remove", "note", "write", "remove_note", "rest"),
            ("add", "working", "write", "add_working", "rest"),
            ("change", "working", "write", "change_working", "rest"),
            ("remove", "working", "write", "remove_working", "rest"))
    for row in rows:
        if row[0] == verb and row[1] == noun:
            return row
    return None


def listed(board, before):
    """The newest conversations, those numbered below before where one is given."""
    # The stand-in is above every number that can be written.
    found = board.query("conversations", {"before": 1000000000 if before is None else before,
                                          "most": 15, "caller": "operator"})
    if unrun(found, "look into the record"):
        return unrun(found, "look into the record")
    rows = found["rows"]
    if not rows:
        if before is None:
            return "No conversation is recorded yet."
        return "There is no conversation before %d." % before
    largest, smallest = rows[0][0], rows[-1][0]
    lines = ["Conversations %d to %d of %d, the newest first." % (smallest, largest, rows[0][3]),
             " No.  Date        Exchanges  Subject"]
    for number, run, exchanges, _, subject in rows:
        subject = " ".join((subject or "").split()) or "(no subject)"
        lines.append("%4d  %s  %9d  %s" % (number, run[:10], exchanges, subject))
    lines.append("To read one: /find conversation %d" % largest)
    if smallest > 1:
        lines.append("For older ones: /find conversations before %d" % smallest)
    return "\n".join(lines)


def opened(board, number, place):
    """Conversation number from exchange place on; place is None where none was written."""
    found = board.query("conversation", {"number": number, "place": 1 if place is None else place,
                                         "most": 20, "caller": "operator"})
    if unrun(found, "look into the record"):
        return unrun(found, "look into the record")
    rows = found["rows"]
    if not rows:
        if place is None:
            return "There is no conversation %d. To see them all: /find conversations" % number
        return ("There is no exchange %d.%d. To see the conversation: /find conversation %d"
                % (number, place, number))
    shown, size = [], 0
    for _, at, _, length, said in rows:
        block = "\n\n%d.%d\n%s%s" % (number, at, said, " [cut]" if length > 4000 else "")
        size = size + len(block.encode("utf-8"))
        if shown and size > SHOWN_ROOM:
            break
        shown.append(block)
    run, first, total = rows[0][0], rows[0][1], rows[0][2]
    last = rows[len(shown) - 1][1]
    where = "Exchanges %d to %d of %d." % (first, last, total)
    if last < total:
        where = where + " For more: /find conversation %d.%d" % (number, last + 1)
    head = "No. %d  %s  %d exchange%s\n" % (number, run[:10], total, "" if total == 1 else "s")
    return head + where + "".join(shown)


def searched(board, asked):
    """The exchanges that hold the words, each under its conversation's number and date, or None
    where no word can be looked for."""
    found, words, span, ending = looked(board, asked)
    if ending is not None:
        return None if ending == NO_WORDS else ending
    runs = []
    for run, _, _ in found["rows"]:
        if run not in runs:
            runs.append(run)
    answered = board.query("conversation_numbers", {"runs": json.dumps(runs, ensure_ascii=False),
                                                    "caller": "operator"})
    # What was found is shown even where its numbers are not to be had.
    numbers = {} if unrun(answered) else {run: number for run, number in answered["rows"]}
    text = "Found in earlier conversations%s: %s." % (span, ", ".join(words))
    for run, _, said in found["rows"]:
        under = "No. %d  %s" % (numbers[run], run[:10]) if run in numbers else run[:10]
        text = text + "\n\n" + under + "\n" + said
    first = found["rows"][0][0]
    if first in numbers:
        text = text + "\n\nTo read one: /find conversation %d" % numbers[first]
    return text


def shown_to(text, room):
    """The text, or its first room characters and the mark of a cut."""
    return text if len(text) <= room else text[:room] + " [cut]"


def one_line(text, room):
    """The text on one line, each run of white space one space."""
    return shown_to(re.sub(r"\s+", " ", text), room)


def first_row(found):
    """The first row of a query's answer, or None where it gave none or did not run."""
    return None if unrun(found) or not found["rows"] else found["rows"][0]


def unwritten(done, see, gone=None):
    """The sentence for a write that did not land, or None where it did. see is the line to
    look with where its outcome is not known, gone the sentence where the row is not there."""
    if done is None:
        return "It is not known whether this was kept. To see: " + see
    if "refused" not in done:
        return None
    if gone and done["refused"] == "no-row":
        return gone
    return "Nothing was changed (%s)." % done["refused"]


def note_of(board, number):
    return board.query("note", {"number": number, "caller": "operator"})


def listed_notes(board, before):
    """The newest notes, those numbered below before where one is given."""
    found = board.query("notes", {"before": 1000000000 if before is None else before,
                                  "most": 15, "caller": "operator"})
    if unrun(found, NOTES):
        return unrun(found, NOTES)
    rows = found["rows"]
    if not rows:
        if before is None:
            return "There are no notes yet. To add one: /add note The locker code is 7194."
        return "There is no note before %d." % before
    below, total = rows[0][5], rows[0][6]
    if len(rows) < total:
        lines = ["Showing %d of %d notes, the newest first." % (len(rows), total)]
    else:
        lines = ["1 note." if total == 1 else "%d notes, the newest first." % total]
    for number, at, _, note, length, _, _ in rows:
        more = " [cut]" if length > 200 else ""
        lines.append("%4d  %s  %s%s" % (number, at[:10], one_line(note, 200), more))
    lines.append("To read one whole: /find note %d" % rows[0][0])
    if below > len(rows):
        lines.append("For older ones: /find notes before %d" % rows[-1][0])
    return "\n".join(lines)


def searched_notes(board, asked):
    """The notes that hold the words, or None where no word can be looked for."""
    words = words_of(asked)
    if not words:
        return None
    while True:
        found = board.query("search_notes", {"words": json.dumps(words, ensure_ascii=False),
                                             "most": 6, "caller": "operator"})
        if not too_slow(found, words):
            break
        words = words[:2]
    if unrun(found, NOTES):
        return unrun(found, NOTES)
    if not found["rows"]:
        return "No note holds: %s." % ", ".join(words)
    text = "Notes that hold: %s." % ", ".join(words)
    for number, at, _, _, note in found["rows"]:
        # The query cuts at 2000, so a text of that length is taken to be cut.
        more = " [cut]" if len(note) == 2000 else ""
        text = text + "\n\nNote %d  %s\n%s%s" % (number, at[:10], note, more)
    return text


def opened_note(board, number):
    found = note_of(board, number)
    if unrun(found, NOTES):
        return unrun(found, NOTES)
    if not found["rows"]:
        return "There is no note %d. To see them all: /find notes" % number
    _, at, _, note = found["rows"][0]
    return "Note %d  %s\n%s" % (number, at[:10], note)


def added_note(board, text):
    failed = unwritten(board.change_state("add_note", {"note": text}), "/find notes")
    if failed:
        return failed
    # The write gives no number: the newest note's is the one just added.
    newest = first_row(board.query("notes", {"before": 1000000000, "most": 1,
                                             "caller": "operator"}))
    row = first_row(note_of(board, newest[0])) if newest else None
    if row is None:
        return "The note is added. It could not be read back. To see: /find notes"
    return "Note %d is added: %s" % (row[0], shown_to(row[3], 4000))


def missing_note(number):
    return "There is no note %d. Nothing was changed. To see them all: /find notes" % number


def changed_note(board, number, text):
    found = note_of(board, number)
    if unrun(found, NOTES):
        return unrun(found, NOTES) + " Nothing was changed."
    if not found["rows"]:
        return missing_note(number)
    old = found["rows"][0][3]
    failed = unwritten(board.change_state("change_note", {"id": number, "note": text}),
                       "/find note %d" % number, missing_note(number))
    if failed:
        return failed
    row = first_row(note_of(board, number))
    if row is None:
        return ("Note %d is changed. It could not be read back. To see: /find note %d"
                % (number, number))
    return ("Note %d is changed.\nBefore: %s\nNow: %s"
            % (number, shown_to(old, 4000), shown_to(row[3], 4000)))


def removed_note(board, number):
    found = note_of(board, number)
    if unrun(found, NOTES):
        return unrun(found, NOTES) + " Nothing was changed."
    if not found["rows"]:
        return missing_note(number)
    failed = unwritten(board.change_state("remove_note", {"id": number}),
                       "/find note %d" % number, missing_note(number))
    if failed:
        return failed
    return "Note %d is removed. It said: %s" % (number, shown_to(found["rows"][0][3], 4000))


def unended(text):
    """The text without the marks of punctuation and the white space at its end."""
    while text.rstrip().rstrip(MARKS) != text:
        text = text.rstrip().rstrip(MARKS)
    return text


def thing_parts(tail):
    """(place, name, amount, value) of a working line, or None where it lacks a place or a
    name. The amount and the value are None where the line leaves them out."""
    parts = tail.split(",", 2)
    # What ends a place or a name counts for nothing, as /remove and /find read it.
    named = [unended(part).strip() for part in parts[:2]]
    if len(named) < 2 or not all(named):
        return None
    amount, value = None, parts[2] if len(parts) == 3 else ""
    third, comma, after = value.partition(",")
    # A mark may end the number only where it ends the line.
    whole = re.match(r"(-?[0-9]{1,15})\Z" if comma else r"(-?[0-9]{1,15})[.!?]?\Z",
                     third.strip())
    if whole:
        amount, value = int(whole[1]), after
    return named[0], named[1], amount, value.strip() or None


def about(amount, value):
    """What is known of a thing: its amount and its value, those that are there."""
    said = [] if amount is None else [str(amount)]
    if value:
        said.append(one_line(value, 200))
    return ", ".join(said)


def stop(said):
    """The full stop of a sentence that ends with said."""
    return "" if said.endswith(".") else "."


def thing_of(board, place, name):
    return board.query("working_thing", {"place": place, "name": name, "caller": "operator"})


def missing_thing(place, name):
    return ("There is no %s in %s. Nothing was changed. To see the place: /find working %s"
            % (name, place, place))


def added_thing(board, place, name, amount, value):
    done = board.change_state("add_working", {"place": place, "name": name, "value": value,
                                              "amount": amount})
    if done and done.get("refused") == "row-stands":
        row = first_row(thing_of(board, place, name))
        said = about(row[3], row[2]) if row else ""
        held = ": " + said if said else ""
        return ("%s holds %s already%s%s Nothing was changed. To change it: "
                "/change working %s, %s, ..." % (place, name, held, stop(said), place, name))
    failed = unwritten(done, "/find working %s" % place)
    if failed:
        return failed
    row = first_row(thing_of(board, place, name))
    if row is None:
        return ("%s is added to %s. It could not be read back. To see: /find working %s"
                % (name, place, place))
    said = about(row[3], row[2])
    held = name + ": " + said if said else name
    return "%s now holds %s%s" % (place, held, stop(said))


def changed_thing(board, place, name, amount, value):
    found = thing_of(board, place, name)
    if unrun(found, WORKING):
        return unrun(found, WORKING) + " Nothing was changed."
    if not found["rows"]:
        return missing_thing(place, name)
    old = found["rows"][0]
    # A change takes every column: what the line leaves out is sent back as it stands.
    done = board.change_state("change_working", {
        "place": place, "name": name, "value": old[2] if value is None else value,
        "amount": old[3] if amount is None else amount})
    failed = unwritten(done, "/find working %s" % place, missing_thing(place, name))
    if failed:
        return failed
    row = first_row(thing_of(board, place, name))
    if row is None:
        return ("%s in %s is changed. It could not be read back. To see: /find working %s"
                % (name, place, place))
    return ("%s in %s is changed.\nBefore: %s\nNow: %s"
            % (name, place, about(old[3], old[2]) or "(nothing more)",
               about(row[3], row[2]) or "(nothing more)"))


def removed_thing(board, place, name):
    found = thing_of(board, place, name)
    if unrun(found, WORKING):
        return unrun(found, WORKING) + " Nothing was changed."
    if not found["rows"]:
        return missing_thing(place, name)
    said = about(found["rows"][0][3], found["rows"][0][2])
    failed = unwritten(board.change_state("remove_working", {"place": place, "name": name}),
                       "/find working %s" % place, missing_thing(place, name))
    if failed:
        return failed
    if not said:
        return "%s is taken out of %s." % (name, place)
    return "%s is taken out of %s. It was: %s%s" % (name, place, said, stop(said))


def listed_places(board):
    # One more is asked for than is shown: the query's own limit leaves `more` false.
    found = board.query("working_places", {"most": 51, "caller": "operator"})
    if unrun(found, WORKING):
        return unrun(found, WORKING)
    if not found["rows"]:
        return ("Nothing is in the working data yet. To add something: "
                "/add working inventory, lamp, 2, brass")
    lines = ["Places in the working data:"]
    for place, things, _ in found["rows"][:50]:
        lines.append("%s: %d thing%s" % (place, things, "" if things == 1 else "s"))
    if found["more"] or len(found["rows"]) > 50:
        lines.append("There are more places than these.")
    return "\n".join(lines)


def listed_place(board, place):
    found = board.query("working_in", {"place": place, "most": 51})
    if unrun(found, WORKING):
        return unrun(found, WORKING)
    if not found["rows"]:
        return "There is nothing in %s. To see the places: /find working" % place
    lines = ["%s holds:" % place]
    for name, value, amount, _, _ in found["rows"][:50]:
        said = about(amount, value)
        lines.append(name + ": " + said if said else name)
    if found["more"] or len(found["rows"]) > 50:
        lines.append("There are more things than these.")
    return "\n".join(lines)


def on_working(board, action, tail):
    """The text that answers a line about the working data, or None where it is not understood."""
    if action == "working_places":
        if len(tail) > 200:
            return TOO_LONG
        return listed_place(board, tail) if tail else listed_places(board)
    if action == "remove_working":
        parts = [unended(part).strip() for part in tail.split(",")]
        if len(parts) != 2 or not all(parts):
            return None
        place, name, amount, value = parts[0], parts[1], None, None
    else:
        read = thing_parts(tail)
        if read is None:
            return None
        place, name, amount, value = read
        if action == "change_working" and amount is None and value is None:
            return None
    if len(place) > 200 or len(name) > 200:
        return TOO_LONG
    if action == "add_working":
        return added_thing(board, place, name, amount, value)
    if action == "change_working":
        return changed_thing(board, place, name, amount, value)
    return removed_thing(board, place, name)


def on_conversations(board, action, tail):
    """The text that answers a line about the earlier conversations, or None where it is not
    understood."""
    if action == "conversations":
        older = re.match(r"(?ai:before)\s+([0-9]{1,9})\Z", tail)
        if older:
            return listed(board, int(older[1]))
        return searched(board, tail) if tail else listed(board, None)
    named = re.match(r"([0-9]{1,9})(?:\.([0-9]{1,9}))?\Z", tail)
    if named:
        return opened(board, int(named[1]), int(named[2]) if named[2] else None)
    return None


def on_notes(board, action, tail):
    """The text that answers a line about the notes, or None where it is not understood."""
    if action == "notes":
        older = re.match(r"(?ai:before)\s+([0-9]{1,9})\Z", tail)
        if older:
            return listed_notes(board, int(older[1]))
        return searched_notes(board, tail) if tail else listed_notes(board, None)
    if action == "add_note":
        return added_note(board, tail) if tail else None
    if action == "change_note":
        wanted = re.match(r"(?s)([0-9]{1,9})[.,:;]?\s+(.+)\Z", tail)
        return changed_note(board, int(wanted[1]), wanted[2]) if wanted else None
    if not re.match(r"[0-9]{1,9}\Z", tail):
        return None
    if action == "note":
        return opened_note(board, int(tail))
    return removed_note(board, int(tail))


def forms(verb):
    """The lines a person can write with one verb, or with every verb where it is None. What a
    crash loses stands with the verbs that write."""
    if verb is None:
        return "Write one of these:\n" + FIND_FORMS + ADD_FORMS + CHANGE_FORMS + REMOVE_FORMS + KEPT
    if verb == "find":
        shown = FIND_FORMS
    elif verb == "add":
        shown = ADD_FORMS + KEPT + "\n"
    elif verb == "change":
        shown = CHANGE_FORMS + KEPT + "\n"
    else:
        shown = REMOVE_FORMS + KEPT + "\n"
    return "Write one of these:\n" + shown + "To see every line: /find"


def understood(board, verb, parts):
    """The text that answers a verb, its noun and the rest, or None where it is not understood."""
    row = gate_input(verb, parts[0].rstrip(MARKS).lower())
    if row is None:
        return None
    noun, action, tail = row[1], row[3], parts[1].strip() if len(parts) > 1 else ""
    # A note's last full stop is the note's, so what is written is kept as typed.
    if verb in ("find", "remove"):
        tail = unended(tail)
    if noun == "working":
        return on_working(board, action, tail)
    if noun in ("note", "notes"):
        return on_notes(board, action, tail)
    return on_conversations(board, action, tail)


def answered(board, verb, rest):
    """The text that answers "/VERB REST". "/find" alone shows every form."""
    parts = re.sub(r"\A[\s.,:;!?]+", "", rest).split(None, 1)
    if not parts:
        return forms(None if verb == "find" else verb)
    text = understood(board, verb, parts)
    return forms(verb) if text is None else text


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
            # A flush the coordinator loop does not confirm leaves the pass as it was.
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
    line = re.match(LINE, text)
    if line:
        board.end({"text": answered(board, line[1].lower(), text[line.end():].strip())})
        return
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
