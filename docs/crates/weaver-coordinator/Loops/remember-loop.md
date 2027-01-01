# Remember loop

**Status:** MERGED.

**Version:** 0.1, 2026-12-28
**Document ID:** `remember-loop`
**Parent:** `weaver-coordinator-PRD`
**Wire file:** `loop-runner/library/remember.py`
**Schema:** `remember-schema.toml`
**Tests:** `crates/weaver-coordinator/tests/recorded_loops.rs`, the three tests of the
/remember loop; `crates/weaver-state/src/engine/sqlite/laid/tests/remember.rs`, the schema

## 1. Purpose and limits

**1.01. Purpose.** The remember loop lets a person ask the agent to search what was
said in any earlier conversation. The loop runs the search, puts what it found in front of the
model, and the model answers from it.

**1.02. Limits.** A person asks for each search. Automatic search is not part of the
loop. The loop writes nothing to state. The model never calls the search: the loop
reads the command and runs the query itself. A decode uses the load's sampling,
adapter and scale.

**1.03. Where it is laid.** No install lays it. It is in the loop library
(`weaver-coordinator-loop-contract` section 8). An operator lays it as a wire file through
admin's `install-loop` (`weaver-admin-Spec` section 4).

## 2. The command

**2.01. Forms.** `/remember REST` or `Examine your memory for REST`, in any letter case.
White space may stand before it. White space or the end of the line follows
`/remember` or `for`. `/remembering x` is an ordinary line. One full stop at the end of
REST is not part of the search. The model is sent the command in one of those two
forms, then REST as typed, its `when` included.

**2.02. When.** A `when` is optional, at the start or the end of REST:

- `yesterday`: the day before the day this run loaded.
- `last week`: from the load's day less 7, with no end.
- `since YYYY-MM-DD`: from that date, with no end.

The load's day comes from the name of the last run in the session's shape.

**2.03. Words.** The words are the runs of letters and digits in REST, less the `when`.
They are lowercased. A final `'s`, common words, one-letter words and doubles are
dropped. The five longest are kept, each cut at 64 characters.

**2.04. The search.** The loop asks the query `search_said` for at most 6 exchanges. If
the query is refused `interrupted` and there are more than two words, it asks once more
with the first two.

**2.05. The endings.** These end the turn with the loop's own text and no decode:

- the load's day is needed and not known;
- the `since` date is no date of the calendar;
- no word is left to look for;
- the search did not run. The text says that this is not the same as an empty record;
- the record holds nothing that matches. The text names the words last asked, and the
  day where a `when` was given.

Where the search finds rows, the loop decodes once. The user message holds a block
headed `[From the record]`, with each exchange under the date its conversation began,
and then the command line. Under the heading stands a sentence that says what the
exchanges are: the answer's `frame` where the query is a row that holds one, else the
loop's own. The heading is always the loop's. The search leaves out a text that begins
with it only where another text follows in the same message. The person's line always
stands last there, so a person can begin a message with the same words.

## 3. The pass and the context

**3.01. An ordinary line** is sent as one user message, its text unchanged. Where
nothing is seated and the context is empty, an empty system message leads it, as in
`bare-loop.md` 2.04.

**3.02. The context is kept** across turns. The loop asks how full it is. Where the
resident tokens and the new message's estimate pass three quarters of capacity, the
loop flushes to the identity prefix. It then recalls the last 40 turns and puts back
what was said in this run in a `[From the record]` block, the newest kept first. That
block and what a search found get at most a quarter each of what the prompt and the
person's line leave, so the rest stands free for the reply. Where nothing is read
back, what a search found is cut to a quarter of the context, the best rows kept. A token is taken as 3
bytes. A conversation's first turn does not know the context's
size, so there the found exchanges stand whole, about 12,000 characters at most.
Where nothing can be read back, the block says so. Where the flush answers `null`, the
loop goes on with no change.

**3.03. An empty context in a later turn** is read back into the same way, with no
flush. A stop can end a turn after the flush and before the decode, and a stop or a
refusal can end one before the first decode is answered. The loop sees it in `fullness`:
`resident` equals `prefix`, or the answer is `null`. After a `null` the context's size is
not known: 1,500 bytes at most are read back, since the message may have been refused for
its size, and the found exchanges stand whole as on a first turn. Nothing was cleared
there, so the block does not say that anything was. Where nothing was said yet, or
`recall` answers nothing, there is no block. A first message whose search found nothing
leaves the next turn so.

**3.04. The answer** is what the decode made, with one exception. A Granite model may
write `</think>`, which ends a thought, with no thought open, and then answer again. The
person then gets what follows the last `</think>`, without the white space around it, as
the loop's own text. The record holds both: the whole text in the decode's
`message.assistant`, and what the person got in the close's `reply_text`. The context
keeps the whole. Named limits:

- a reply that quotes `</think>` on purpose loses its start;
- a reply that was cut at a limit goes whole, mark included, so that its cut is told;
- so does a reply with nothing after the mark.

**3.05. A load starts a new conversation.** Turns of an earlier run are not put back.
They are reached by a search. A run that plays on starts none: the loop gets the
source's turns up to the cut as this run's own, so they are put back.

## 4. The schema

**4.01. The file** is `remember-schema.toml`. It is template 1 with its `routes`, two
more tables and three more queries. A schema is laid once and is never replaced
(`weaver-admin-Spec`), so this one needs a new agent.

**4.02. The queries.**

| Query | Answers |
| --- | --- |
| `entry` | The value under one key. |
| `search_said` | Exchanges that hold the words: most words first, then newest. |
| `search_notes` | Notes that hold the words: most words first, then newest. |
| `ste_pairs_with` | Pairs whose original or STE form holds a text, newest first. |

The loop asks `search_said` alone. Its `caller` parameter changes no row: it records
who asked.

`search_said` leaves out a turn that holds no `loop.ask`. The coordinator loop runs one
such turn, the request for a summary at an unload (`weaver-coordinator-Spec` section 6).
No person said it, and the loop did not run it.

**The same question counts once.** Where the person's message holds one of the words,
turns with the very same message are one row, the newest. So a question asked again and
again leaves room for its answer. Another wording is another row. A message that holds
none of the words, such as "Tell me more.", is found by its replies, and each stands.

**4.03. Two empty tables.** `notes` is for what the agent keeps: its own notes, and
those a person asks it to keep. `ste_pairs` is for a text beside its STE form. Their
appends, `add_note` and `add_ste_pair`, are declared. No act fills either table yet.
What was said is in the messages, and nothing changes it there. Each table states its
`access` (`weaver-types-Spec` section 2.1): `notes` is `open`, `ste_pairs` is `adds`,
and `entries` and `routes` are `read`.

**4.04. One JSON text.** A pair holds `original`, `ste`, `passed` and `made_by` in one
JSON text, because an append hands a row one received text (`weaver-types-Spec`
section 2.1). `ste_pairs_with` answers them as columns.

## 5. What it shows in the record

**5.01. The search.** The `loop.ask` of the `query` ask holds the words, the bounds and
the rows returned. It shows what the search found, not what the model read.

**5.02. The prompt.** A fact entered the prompt where the turn's `message.user` holds it
and stands before that turn's `model.request`.

**5.03. An ending** has no `model.request`. Its `turn.closed` names the reply by the
digest of its text.

## 6. Limits

- **Spelling, not meaning.** A word finds only its own letters.
- **Substring matches.** `cat` also matches `concatenate`.
- **A curly apostrophe** and a straight one are the same.
- **Capitals** match in ASCII letters alone. The store's `lower` changes no other
  letter, so a recorded capital with an accent is not found.
- **A question is an exchange too.** Exchanges with the same number of the words are
  given newest first, so a fact asked about often in ordinary lines can be pushed out of
  the 6 by the questions.
- **Days** are UTC, and are taken from the load of a run, not from the time of a
  message. `yesterday` is the day before this load's day.
- **The cut.** An exchange gives its first 2,000 characters. A word found past them
  still selects the exchange, and the text returned does not show it.
- **Five words** at most, and 6 exchanges at most.
- **The time bound** of a query is 500 ms. Measured before this act, 5 words over
  10,000 exchanges of about 2,000 bytes took 331 ms, and over 15,000 took 498 ms.
- **A search is never found by a later one.** A turn whose message is the command is left
  out whole, its reply too, because the reply came from the record. So the reply to a
  search never stands before the fact. **A fact typed inside a command line is lost to
  every later search:** say it in an ordinary line.
