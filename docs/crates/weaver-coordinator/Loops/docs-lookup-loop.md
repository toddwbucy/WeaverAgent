# Docs lookup loop

**Version:** 0.1, 2026-12-24
**Document ID:** `docs-lookup-loop`
**Parent:** `weaver-coordinator-PRD`
**Wire files:** `loop-runner/library/docs-lookup.py`, and its control,
`loop-runner/library/docs-lookup-control.py`
**Schema example:** `docs-lookup-schema.toml`, beside this document
**Tests:** `loop-runner/test_docs_lookup.py`, and
`crates/weaver-state/src/engine/sqlite/laid/tests/docs_lookup.rs` for the schema example

## 1. Purpose and limits

**1.01. Purpose.** The loop is for a coding agent whose model runs programs with
shell-con's tools. Where the newest program of a decode failed, the loop asks for the
request again, once, and puts beside it the documentation of the library names that the
error holds. The model asks for none of it and sees no search. It reads text.

**1.02. The control.** `docs-lookup-control.py` is the same file but its docstring and
one constant, `SHOW_HITS`. It sends every ask the lookup loop sends, the searches among
them, and leaves the hits out of the second decode's message. Two runs under the two
loops then differ in the hits the model reads and in nothing else. The searches stay in
the control for two reasons:

- A decode's seed is keyed by its ask's `tag`, its place among the pass's sends
  (`weaver-coordinator-loop-contract` sections 2.2 and 7). A control that sent fewer
  asks
  would decode under another seed.
- The control's record then says, for each turn, what the search would have found.

**1.03. Tools with no second decode is the bare loop**, `library/bare.py`
(`bare-loop.md`), laid on an agent that has the tools: the tool rounds run inside its
one decode. It needs no file of its own.

**1.04. Limits.** The loop writes no state and keeps nothing between passes. It sends no
sampling, adapter or scale. It decodes at most twice. It reads only the newest tool
result of the turn, so it does not see a program that failed before a later one
succeeded, nor one whose failure a later `write_file` follows, and calls of one round
are read by the last alone. It judges the program's end and not the reply: a model that
saw the failure and answered correctly without another run is asked again.

**1.05. Where it is laid.** No install lays either file. They are in the loop library
(`weaver-coordinator-loop-contract` section 8), and an operator lays one through admin's
`install-loop` (`weaver-admin-Spec` section 4) on an agent whose laid schema declares
the two queries of section 4.

## 2. The pass

**2.01. Order.** Each pass sends these asks, in this order, each after the last one's
return:

1. `seated`.
2. `flush` with `keep` 0. The loop judges the answer as the bare loop does
   (`bare-loop.md` 2.02) and refuses the pass where the bare loop does.
3. A decode of the request, its delta the bare loop's (`bare-loop.md` 2.03).
4. `query` `last_tool_result`, with no parameters.
5. `query` `find_docs`, from 0 to 5 times (section 3), only where step 4 shows a
   failure.
6. `flush` with `keep` 0, judged as in step 2.
7. A decode of section 2.04's message. The pass ends with it as the reply, or with no
   reply where it halted.

**2.02. Where the pass ends sooner.**

- Step 3 halted: the pass ends with no reply.
- Step 3's `cut` is not `null`, a leave having cut its tool round, or step 4 does not
  show a failure: the pass ends with the first decode as its reply.
- Step 6 is not confirmed: the same. A second decode on a context not known to be clean
  is not asked.

**2.03. What a failure is.** The loop reads the text that the model saw. It cannot read
the tool's own events, since a named query reads the store's `turn`, `event`, `message`
and `part` alone (`weaver-state-Spec` section 3). `tool.call.completed` is the record
that marks an outcome, and the two readings agree by this table, but in two rows:

| The tool's end | The text, `part.content` | The loop | `tool.call.completed` |
| --- | --- | --- | --- |
| a program ended with status 0 | its JSON object, `exit` 0 | no failure | `result`, no failure |
| a program ended with another status | the object, `exit` not 0 | **failure** | `result`, **failure** |
| a program ended by a signal of its own | the object, `signal` for `exit` | **failure** | `result`, **failure** |
| `write_file` landed | an object with `path` and no `exit` | no failure | `result`, no failure |
| the clock killed the call | `the command ran past the clock and was killed`, then what it had printed | **failure** | `killed` by `clock`, **failure** |
| the turn's total tool time ended it | `the turn's total tool time ran out and the command was killed`, then what it had printed | cannot say | `killed` by `clock`, **failure** |
| the limit on memory ended it | `the command ran out of memory and was killed; use less memory`, then what it had printed | cannot say | `killed` by `memory`, **failure** |
| the stop, the unload, a flow failure or a fault ended it | another sentence | cannot say | `killed` by another cause, cannot say |
| the call was refused | `the call was refused: ` and the reason | cannot say | `refused`, counted apart |
| the machinery failed | `the tool machinery failed: ` and the detail | cannot say | `errored`, counted apart |

**The first row where they differ:** a turn whose tool time is used up runs no further
tool call (`weaver-coordinator-Spec` section 6), so a second decode could run nothing, and
the loop asks for none. The record marks the same `killed` by `clock` for both clocks, and
only the text tells them apart.

**The second is a kill for memory.** The kernel ends the program, so no error names what
to look up, and the text already tells the model to use less memory. The loop asks for no
second decode.

**Cannot say is never a failure**, and the pass ends with its first decode. These cannot
say either: a query answered `null` or refused, a `null` content, a text in no shape of
the table, and an answer with no row. A turn that called no tool has no row.

**2.04. The second message.** It has one text block, after the empty system message
where nothing is seated:

```text
<the request, unchanged>

Your last answer was:
<the reply's code>

The last program you ran failed: <how it ended> The end of its error output:
<the end of the error>

The documentation of the installed libraries for the names in that error:
<the hits>

Answer the request again, whole and corrected.
```

- **The reply's code** is the text of the reply's last closed code fence, of backticks
  or of tildes and closed by the same mark at least as long, marked
  `python`, `python3` or `py`, or of its last closed one where none is so marked, or the
  whole reply where it has none, its first 6,144 bytes. An empty one leaves its two
  lines out. The loop does not hold the program the tool ran, which is an argument of
  the call: the message calls the two by two names.
- **How it ended** is `it ended with exit status <n>.`, `it was ended by signal <n>.` or
  `it ran past its time limit and was killed.`
- **The end of the error** is the last 1,024 bytes of the program's standard error,
  since a traceback's last line names the error. Where there is none, or it crossed as
  base64, the message says `It wrote no error output that can be shown.` instead.
- **The hits** are section 3's. The heading and the hits are left out where there are
  none, and always in the control. Nothing else of the message changes.

**2.05. The bounds** are named constants at the top of the file, in UTF-8 bytes, each
cut between characters. The request is not cut. Where the prefix, the message and the
generation do not fit the context, the decode halts `refused`, and the pass closes with
that refusal: a halted pass delivers no earlier decode
(`weaver-coordinator-loop-contract`
section 3.2).

**2.06. Text from outside.** The error and the documentation are text the agent did not
write. The loop places them in a `user` message and gives them no other standing. That a
message's text is read as text, and never as a turn's marker, is the model organ's to
hold.

## 3. The search

**3.01. The names.** The loop reads the last traceback in the error: its exception line,
the first line after the last frame that is not indented, and its library frames, those
in a file beneath a `lib/python3.<n>/` folder. The exception line gives names by its
shape:

| The line holds | The names, in order |
| --- | --- |
| `module 'm' has no attribute 'a'`, `cannot import name 'a' from 'm'` | `m.a`, then `a` |
| `'C' object has no attribute 'a'`, `type object 'C' has no attribute 'a'` | `C.a`, then `a` |
| `f() got`, `f() missing`, `f() takes`, `invalid keyword argument for f()` | `f`, then its last part. `C.__init__` and `C.__new__` give `C` |
| `No module named 'm.n'` | `m.n`, then `n` |
| `name 'a' is not defined` | `a` |

- **A member is sought by its own name too**, since the corpus holds an inherited member
  under the class that defines it: `DataFrame.to_csv` is at
  `pandas.core.generic.NDFrame.to_csv`.
- A name alone is sought first inside the package the line names, or, where it names
  none, inside the innermost library frame's package, and then everywhere.
- A name that the reply's code defines with `def` or `class` is not sought, nor is a
  member of a class that it defines. A definition begins its line, so a comment that
  names one defines nothing. A line of a longer string that is written as a definition
  counts as one.
- After the line's names come the function of the innermost library frame and that of
  the outermost one, the call the program made, each inside its module. A name that
  begins with an underscore is passed over.

**3.02. The search text.** Each name is one quoted phrase over the index's names, `{name
aliases} : "<name>"`, joined by `AND` to its package's or its module's where it has one.
A name is sent only where it is ASCII letters, digits, underscores and dots in an
identifier's form, 128 bytes at most, so no text of the error can leave the quotes or
add a term. The text of the documentation is not searched.

**3.03. The hits.** The loop sends the searches one at a time, 5 at most. The first
whose rows bear the name sought gives the hits, at most 3 of its rows in their order. A
row bears a name where its name, or one of its aliases, is that name or ends with `.`
and it. A search refused, `interrupted` by the query's time bound among them, or
answered `null`, or whose rows do not bear the name, gives none, and the next is sent.
**Where no search gives a hit the second decode goes on without them**, so its message
is the control's.

**3.04. A hit's text** is its name, package and version on one line, its signature, cut
at 600 bytes, then the start of its documentation. The hits take 2,048 bytes in all,
each an equal share of what is left when its turn comes.

## 4. The schema

**4.01.** `docs-lookup-schema.toml` holds the tables, the election and the two queries.
An operator's schema file takes them beside its own tables.

- **`last_tool_result`** answers one column, the text of the open turn's newest tool
  result. The turn is the newest `turn.started`'s, which lands before the pass opens
  (`weaver-coordinator-loop-contract` section 3.3), so an older turn's result never
  answers.
  A turn that called no tool answers no row. A text past 8,192 characters could pass the
  answer's bound, 65,280 bytes, and then no row would answer. So a longer one answers a
  program's object without its standard output, its standard error's last 8,192
  characters kept, and any other text's first 8,192.
- **`find_docs`** takes `q`, the index's own expression, and answers at most 5 rows of
  `name`, `kind`, `package`, `version`, `signature`, `aliases`, `body` and `exact`. A
  row whose whole name is quoted in `q` comes first, then one with such an alias, then
  one whose name or alias ends in `.` and a quoted name, dotted or not, the shortest
  name first, then the rest
  by rank. The loop reads the columns by name and passes over a row that lacks one it
  needs.
- **The election carries `message.tool_result`'s `content`.** Without it the store holds
  the event and no text, `last_tool_result` answers a `null`, and the loop never sees a
  failure.

## 5. What it shows

**5.01. The record.** Each ask is a `loop.ask`. The turn's `last_tool_result` answer
shows whether a failure was seen, its `find_docs` asks what was sought, and their
answers what was found. The second decode's own messages show what the model read. A row
found and not shown to the model is a row that does not bear the name, a row past the
third, or any row under the control: the run's loop digest says which loop ran.
