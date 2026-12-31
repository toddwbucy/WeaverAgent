# weaver-link - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-12-29 **Document ID:** `weaver-link-Spec` **Implements:**
`weaver-link-PRD` **Editorial:** Per the Working Rules.

---

## 1. The package

`crates/weaver-link` came from `toddwbucy/WeaverWeb`, byte for byte, with its history
left there. It names its own edition and license, and inherits nothing from the
workspace.

**What crosses the link is said in `weaver-web-Spec`** in `toddwbucy/WeaverWeb`,
sections 7.2, 7.4, 8.2 and 8.3 most of all. A section number in a comment of this
package ("Spec 7.2") is a section of that document as it stood at
d9da2c64c7970c68499cab904e8e555aad4f96a8, the commit the package came from. **An act
that changes the language writes the new text here** and names the section it replaces,
which Weaver Web then takes out. A change of it takes two pull requests, one here and
then one in Weaver Web, which uses this package at an exact commit.

## 2. The copies it carries

Some of its fixtures also stand in this repository. They came as copies, so that every
byte could be compared with Weaver Web's:

- The four schema and query fixtures under `tests/fixtures/` are the same bytes as those
  of `crates/weaver-types/tests/fixtures/`.
- `tests/fixtures/weaver_board.py` is an older `loop-runner/weaver_board.py`, pinned by
  its digest.
- `src/schema_file/schema-file-ffb67401.md` is a copy of section 2.1 of
  `weaver-types-Spec`, read at the commit that its first line names. Its forty-six trace
  kinds hold `tool.files`, which no rule names. A server built before the kind refuses a
  rule that names it until it is built anew.

## 3. The lock file

Each library that the package brought stands in `Cargo.lock` at the version that Weaver
Web's lock file held. No package that stood here before changed its version, or a
version it depends on.

## 4. Tests

The package's own unit tests hold its behaviour. One test, `colour_probe`, is marked
`#[ignore]`: another test starts it in a child process.

## 5. A replay from a page

This section is new text and replaces no section of `weaver-web-Spec`. It says how
Weaver Web asks admin-con for a replay, over the link. What a replay is, what each
member may hold and what admin answers are section 8.21 of
`weaver-admin-operator-contract`, the **contract** below, and are not said again here.
**The server** is Weaver Web's end of the link. The **stream** is the contract's.

### 5.1 The word in the hello

**admin-con states the capability `replay`** only where its service opened at the
contract's version 13. The server offers a replay where the hello has both this word and
the line `replay` in its ceiling. The word says that admin-con and the service know the
ask, and the line says that the operator's rule grants it. Where the word is absent,
the server sends no frame of this section, and the page says that the appliance does not
take a replay yet.

**Playing on has a word of its own, `play_on`** (section 5.7). admin-con states it with
`replay`. Where it is absent, the server sends `go_on` as `null` alone.

### 5.2 The frames

Four frames, each one line of the link. The server sends the first two. The third is
admin-con's, and so is the last, the `verb` frame that answers every verb ask.

```json
{"svc":"replay","id":41,"principal":{"kind":"person","person_id":"pe-0123456789abcdef"},"source":{"session":"s-a1","run":"2026-12-30T04:19:02.113Z-a1-0123456789abcdef","through":1},"session":"s-a1.replay-1","go_on":null,"elect":{"readout":false,"surprisal":false,"field":null},"bytes":334,"sha256":"200ce8d2c204f1b15856a0be04490573de0af46a18b244d67733338c8d04badc"}
{"svc":"replay_part","id":41,"n":1,"bytes":"eyJzZXNzaW9uIjoicy1hMS5yZXBsYXktMSIsImVsZWN0aW9uIjp7ImFsbF9raW5kcyI6ZmFsc2UsImtleXMiOlt7ImtpbmQiOiJtZXNzYWdlLnVzZXIiLCJwYXRocyI6WyJyb2xlIiwiY29udGVudCJdfV19fQp7ImVudmVsb3BlIjp7InNlc3Npb24iOiJzLWExLnJlcGxheS0xIiwicnVuIjoiMjAyNi0xMi0zMFQwNDoxOTowMi4xMTNaLWExLTAxMjM0NTY3ODlhYmNkZWYiLCJ0dXJuIjoidC0xIiwia2luZCI6Im1lc3NhZ2UudXNlciIsInNlcXVlbmNlIjoiNiJ9LCJwYWlycyI6eyJjb250ZW50IjpbeyJ0eXBlIjoidGV4dCIsInRleHQiOiJIZWxsby4ifV0sInJvbGUiOiJ1c2VyIn19Cnt9Cg=="}
{"svc":"replay_held","id":41,"n":1}
{"svc":"verb","id":41,"outcome":{"verb":"replay","agent":"a1","exit_code":0,"answer":{"kind":"replaying","run":"<the new run>","session":"s-a1.replay-1","source":{"session":"s-a1","run":"2026-12-30T04:19:02.113Z-a1-0123456789abcdef","through":1},"turns":1},"raw_stdout":null,"stderr":null,"took":{"started_ms":1798604342113,"elapsed_ms":41200}}}
```

- **`replay`** is the ask. Its members are those of the contract's ask but `frames`,
  with the link's `id` beside them. Every member is present, `go_on` and `elect.field`
  as `null` where they hold nothing. `bytes` and `sha256` are the whole stream's.
- **`replay_part`** carries a piece of the stream in standard base64. Every part but the
  last is 1048576 bytes before the base64, and the last is what remains. So `bytes`
  alone gives the number of parts, and no frame states it. `n` counts from 1.
- **`replay_held`** says that admin-con holds the parts up to `n`. With `n` 0 it
  answers the ask, and says that the first part may come.
- **`verb`** is the one final answer, whatever became of the ask (section 5.5).

**A part is not a frame of the contract.** admin-con cuts the stream again, into the
contract's frames of at most 262144 bytes, and counts them. The server neither chooses
nor names that number.

### 5.3 The exchange

1. **The server holds the whole stream before it asks**, since the ask names its size
   and its digest. It sends `replay`.
2. **admin-con judges the ask before any part**: the ceiling's line, each member's shape
   and range as the contract's table has them, and that it holds no other replay. It
   answers `replay_held` with `n` 0, or the `verb` frame, and then no part is owed.
3. **The server sends part 1, and each later part only after the `replay_held` before
   it.** Between two parts the link carries every other frame both ways, so a `show`, an
   `ack` or a line of the feed waits behind one part at most.
4. **With the last part admin-con judges the whole**: the count of bytes and the digest.
   The ask then takes its place among the waiting verb asks, and the last `replay_held`
   says so. Where the stream is wrong, or no place is free, the `verb` frame comes
   instead of it.
5. **From there it is a verb ask like every other**: it waits its turn, the feed is
   drained before it, it holds the one invocation slot, and `verb_bound_secs` bounds it.
   admin-con sends the contract's ask and then its frames from memory, so the contract's
   times never wait on the link.
6. **The answer comes once the model is loaded and the first trace's stream is held**,
   and not at the replay's end. The lines of the new run follow it on the feed. The
   second trace tells how the replay goes on and ends, and so does `show`.

**Collecting holds nothing of the agent.** No run stands, no slot is taken, and a verb
asked meanwhile runs. An `unload` that the replay needs can so be asked before it or
while the parts cross.

### 5.4 The bounds

| What | Number | Past it |
| --- | --- | --- |
| A line of the link | 4194304 bytes, as every line | the connection closes, as today |
| The stream | 1 to 67108864 bytes, the contract's | refused at the ask |
| The parts | 1 to 64, by `bytes` | a part past the last is dropped |
| A part | exactly 1048576 bytes, the last 1 to 1048576. In base64 at most 1398104 characters | the ask is refused, and what is held is dropped |
| The wait for a part | 30 seconds from the `replay_held` before it | the same |
| All the parts | 600 seconds from the `replay_held` with `n` 0 | the same |
| Replays collected, waiting or running at once | one for each admin-con | a second ask is answered `busy` |
| Asks waiting | 16, as every verb ask, judged when the last part is in | `busy`, and what is held is dropped |

**So admin-con holds one stream at most**, in memory alone. While one is collected,
waits or runs, a second ask is answered `busy` before a part is sent. It writes nothing
of a stream to a disk or a log. Its log names the source, the cut, the size and the
digest.

### 5.5 What the server reads

The `verb` frame has either `outcome`, where admin answered, or `error`, where the ask
did not come so far. **No kind of error is new.**

| The frame | It means | The server |
| --- | --- | --- |
| `outcome`, `exit_code` 0, `answer` of kind `replaying` | the replay stands. `answer` is the contract's object, untouched, `run` the new trace's | keeps `run` beside the source |
| `outcome`, `exit_code` 1 | admin refused. `answer` is the contract's refusal, untouched, with `cause`, `recorded` and `declared` where it has them, and `stderr` the detail | does what the contract's table says for it |
| `error` `outside_ceiling` | the ceiling lacks `replay` | has a defect |
| `error` `not_granted` | the operator's rule changed since the hello | shows it |
| `error` `busy` | another replay is collected, waits or runs in admin-con, or 16 asks wait, or the service holds another run of the agent, which the message names | asks again later |
| `error` `not_started` | nothing ran. An ask or a part out of its shape, a part late, a digest that is not the stream's, admin-con stopping, or a refusal of the service before its run. The message says which | sends the whole again once, under a new `id` |
| `error` `unknown` | the replay may stand. The bound passed, or the service was lost after it had begun | reads the next `show` |
| `error` `fault` | the root program ended without an answer | reads the next `show` |

**A refusal while parts cross** reaches the server in place of a `replay_held`. It sends
no more parts under that `id`. A part that was on its way is dropped without an answer.
**A server that hears nothing for 30 seconds after a part** sends nothing more under
that `id`, and admin-con's own bound drops what it holds.

### 5.6 When the link drops

**Nothing of an exchange outlives its connection.** An `id` belongs to the connection,
no part is kept for the next one, and the server begins again with the ask.

| The link drops | What stands |
| --- | --- |
| before the last part is held | nothing. admin-con drops what it holds |
| after the last `replay_held`, the ask still waiting | nothing. An ask that waits goes with its connection, as every ask does |
| while the ask runs | the run goes on, and its answer is lost |
| after the `verb` frame | the replay goes on. It never needed the link but for its trace, which waits in the service's buffer as every trace does |

**The server tells these apart by the next `show`**, which admin-con's new connection
answers only once the invocation before it has ended. Its member `replay` names the
second trace's `session`, and the server chose that name. The replay stands where the
two are equal. Where `show` says that the agent is down, it does not stand: it never
began, or was refused, or has ended since. Lines of the feed under that session say how
far it came, and where there are none it did not begin.

**For a playing on the session tells nothing**, since it is the source's own (section
5.7). The server compares two other things, both in `show`: `source` of the member
`replay`, which must be the ask's, and `run` of the member `load`, which must be a run
that the server did not know when it asked. Where both hold, that run is the one asked
for. Where `show` names a run that the server knew, the agent was not down and the ask
was refused. Where the agent is down, it does not stand. The feed's lines of a new run
whose name ends in `-play-on`, and whose `load` names the source in `built_from`, say
how far it came, and where there are none it did not begin.

**A name for the session that admin may have seen is not used again**, or `show` could
point at an earlier replay. After `busy` and `not_started` nothing ran, and the same
stream goes again as it is. After anything else, a lost answer among them, the server
makes the stream anew under another name.

### 5.7 Playing on

**The ask is the same frame with `go_on` an object**, the contract's (its section
8.21.1), and the stream holds its two streams, one after the other. admin-con judges that
`go_on` is `null` or an object and no more. The root program judges what is in it, and a
word that is not built comes back as its refusal, `replay_refused` naming `go_on`.

**The new run stands under the source's session.** So `replaying` and `show`'s member
`replay` name `source.session` as their `session`, and the name that the ask gave in
`session` is the first stream's alone. The server tells one that stands by `source` and
by the `run` that `replaying` named.

**The answer comes before the turns are fed**, and a line that a person sends meanwhile
finds no gate. The server lets a person write once `show` has the `outcome` `certified`.

### 5.8 What the tests hold

The tests prove each: the capability stated at version 13 and not below;
an ask refused before any part, for the ceiling, for a member out of its range and for a
second replay; a stream of one part and one of three, handed to the service byte for
byte in the contract's frames; a part out of order, one of the wrong size, one that is
no base64 and one late, each answered `not_started` with nothing sent to the service; a
wrong digest the same; a `go_on` that is an object carried to the service as it was
sent; a link cut between two parts and one cut while the ask runs; a `show` answered
between two parts; and admin's `replaying` and one `replay_refused` carried untouched.

## 6. The save points kept, from a page

This section is new text and replaces no section of `weaver-web-Spec`. It says how
Weaver Web asks admin-con to say how many save points an agent keeps, and which are
marked to stay. What each value may hold and what admin answers are section 8.22 of the
contract.

**admin-con states the capability `keep`** only where its service opened at the
contract's version 14. The server sends the frame where the hello has both this word and
the line `keep-save-points` in its ceiling.

**The frame is `keep_save_points`.** It holds `id`, `principal` and exactly one of
`keep`, `mark` and `unmark`. `keep` is the number to keep, 1 to 1000. `mark` and
`unmark` are each an object of `save_point`, 64 lowercase hex characters, and `owner`,
`person` or `tp-` and 16 lowercase hex characters.

```json
{"svc":"keep_save_points","id":5,"principal":{"kind":"server"},"keep":10}
```

**The `verb` frame answers it**, its verb `keep-save-points`. `answer` is the contract's
object, untouched: `save_points_kept` or `save_point_not_here` with `exit_code` 0, or
`keep_refused` with `exit_code` 1.

**A value out of its shape is not run.** So is a frame that holds none or more than one
of the three. admin-con answers `not_started` before it opens a connection, and the link
stands. A frame whose member is of another type, or whose mark holds a member more or
less than the two, does not parse, and the link takes it as it takes any other frame
that does not.

The tests prove each: the capability stated at version 14 and not below; each of the
three forms carried to the service and answered; none, two and a value out of shape
answered with nothing sent; and a service of version 13 opened at 13 and sent no ask.

## 7. The names on a line at the gate

This section is new text. It replaces, in section 8 of `weaver-web-Spec`, that a hello
on the gate plane states no capability.

**gate-con states the capability `line_names`**: the agent's gate takes `conversation`,
`person` and `run` on a request line, and the report of a delivered reply
(`weaver-gate-world-contract` section 2). It is the one capability of the gate plane.

```json
{"svc":"hello","agent":"karl","plane":"gate","capabilities":["line_names"],"uid":975}
```

**The server sends none of these to an agent whose gate-con does not state it.**
Such a gate would refuse the whole line. Where it is stated, a page sends `run` with
every message that a person writes to a run on the screen, so that the words reach that
run or none.

**It speaks for the build that gate-con came with**, and gate-con cannot see which build
serves: the gate's socket holds request lines and nothing else. After an update a run
may stand that the older build serves. Its gate refuses a line with a member that it
does not know, no turn opens, and the server shows the refusal as any.

**The `turn` frame carries the three beside its text**, each optional and left out where
there is none. gate-con puts each that it was given into the line at the gate as it
stands, and the bound of a line holds for the whole of it. What a name may hold is the
gate's to judge.

```json
{"svc":"turn","id":7,"text":"hi","conversation":"garden","person":"pe-0123456789abcdef","run":"r-1"}
```

**No frame carries the report of a delivered reply yet.** The agent's gate takes one, and
the link has no way to bring it there.

A server that does not know the word ignores it.

The tests prove that gate-con states the word and nothing of the admin plane's; that the
hello above parses; that all three names go from the frame to the line at the gate, and
that a frame without them makes the line that holds the text alone; and that the bound
is judged with the names in the line.

## 8. The feed of a fork

This section is new text and replaces no section of `weaver-web-Spec`. It says how the
feed of an agent's forks crosses beside the agent's own, on the operator's approval of
2026-12-31. What the feed holds is section 8.5.6 of the contract. Everything of
`weaver-web-Spec` section 7.11 holds for it but what stands here.

**admin-con states the capability `side_feed`** beside `feed`, only where its service
opened at the contract's version 15.

**`feed_next` and `feed_ask` hold `side`**, `true` for the feed of the forks and left
out for the agent's own. To a connection that stated `side_feed` the server sends a
second `feed_next` as the plane opens, with the last side instance that it holds and the
next number:

```json
{"svc":"feed_next","instance":"51de51de51de51de","next":7,"side":true}
```

**admin-con opens a side connection only once it has that one.** A server that knows no
side feed never sends it, so it is never sent a side line. It would take the side
instance for the agent's new main one.

**`feed_instance` holds `beside` on a side feed alone**, the instance of the agent's own
feed. It goes at each opening, before any side line. admin-con reads it from the
service's `open`, since a connection that goes on from a later line never carries line
1:

```json
{"svc":"feed_instance","instance":"51de51de51de51de","beside":"0123456789abcdef"}
```

- **The other feed frames are as they are.** Each names its instance, and by that the
  two sides know which feed it is of. A `feed_from` or a `feed_stored` of an instance
  that neither connection carries is dropped.
- **`conn` counts over both kinds** of connection, so one number names one connection.
- **The agent's own line goes first** where both wait. The drain before a verb waits for
  the agent's own feed alone.
- **A side connection sends no `door`.** That word is the agent's own trace's.
- **`trace_full` is asked for the agent alone.** The service gives the side buffer the
  same size and setting.

The tests prove each: the capability stated at version 15 and not below; no side
connection before the server's word, and none for a word sent to a connection that did
not state it; the instance and `beside` before the first side line; one count over both
connections; a `feed_stored` of each instance taken on its own connection; and the
agent's own line first where both wait.

## 9. A fork, from a page

This section is new text and replaces no section of `weaver-web-Spec`. It says how a
page's fork reaches the service, on the operator's approval of 2026-12-31. What a fork
is, what it needs and what it answers is section 8.23 of the contract.

**admin-con states the capability `fork`** only where its service opened at the
contract's version 15. The server sends each frame where the hello has the word and the
frame's line, `fork` or `end-fork`, stands in the ceiling.

**`fork` is `replay` in everything of section 5**, by its own name: the same members,
the same parts by `replay_part` and `replay_held`, the same bounds and waits, and the
same `verb` frame at the end, its verb `fork`. Two things differ:

- `go_on` is always an object. A `null` is answered `not_started` before any part.
- admin-con holds one stream, of a replay or of a fork. While it holds one, an ask of
  either is answered `busy`.

**`end_fork` holds `id` and `principal`**, and the `verb` frame answers it, its verb
`end-fork`:

```json
{"svc":"end_fork","id":7,"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}
```

**What the server reads.** `answer` is the contract's object, untouched: `forking`,
`fork_ended` or a refusal. So is `fork_cut` beside an unload's. Two refusals are the
service's and come before anything ran, each with its reason in `message`:

| `error` | When | What the server does |
| --- | --- | --- |
| `not_started`, naming `side_feed_closed` | no side connection stands at the service | waits for the side feed (section 8) and asks again |
| `busy`, naming no run | lines of the last side run are not all taken | takes them, and asks again |

The tests prove each: the capability stated at version 15 and not below; a stream of two
parts handed to the service byte for byte under `fork`; a replay asked meanwhile
answered `busy`; a `null` in `go_on`, and either line in a `verb` frame, answered with
nothing sent; `side_feed_closed` told with its word; and a ceiling without the lines.
