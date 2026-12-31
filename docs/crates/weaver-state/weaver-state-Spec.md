# weaver-state - Spec

**Status:** MERGED. In `main` and the source of truth.

**Date filed:** 2026-08-18
**Document ID:** `weaver-state-Spec`
**Parent:** `weaver-state-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #230

---

## 0. What this document is

How the store primitive is represented: its process, its store and the save points
that carry it across loads, its territory, the agent's laid schema it stands, and
the shapes both halves of the seam take. Written from the merged corpus
alone. The charter carries every why, and where reasoning appears here it
restates a charter clause and cites it. The serve half stood deliberately
absent until its first asker shaped it, per the charter's cell, and arrived
with the context-injection loop's act of 2026-08-19 at section 4.

## 1. The crate

A binary crate, one process per run of one agent, spawned at load and retired at
unload while its holdings stand in the latest save point, per `weaver-state-PRD`
sections 3 and 4. The charter's one sentence is asserted at the crate: custody without
policy. **The store initiates nothing and holds only its schema's shape**, and the
judging and the ranking are the loop's, made through the SPU and recorded on the
trace before they reach this crate as distillates, per the charter's section 2.
Review checks it by reading the crate's surface for any door a judgment could enter
by.

```graph
node: state-custody-without-policy
kind: assertion
tag: review

edge: asserts
from: weaver-state
to: state-custody-without-policy
```

**The manifest declares two internal crates in `[dependencies]`, `weaver-types`
and `weaver-traits`.** `weaver-types` has its consumers: `src/main.rs` parses the laid
schema through `weaver_types::parse_schema`, and `src/engine/sqlite.rs` stands the
declared tables from its schema types. That floor link is declared at charter section 1,
and the operator's ruling of 2026-09-14 kept it while it had no consumer.
`weaver-traits` has its consumer: `src/typed.rs` decodes a message kind's `role`
and `content` through `weaver_traits::Role` and `weaver_traits::ContentBlock`, the
types the coordinator loop renders them from, per section 3's typed landing, and charter
section 1 declares that floor link beside the first.

**`weaver-trace` stands in `[dev-dependencies]` for this crate's tests alone.**
They build the opener and distillate through `weaver_trace::opener` and
`weaver_trace::distill` rather than by hand. Production imports nothing from it,
and the dependency cell is closed by the operator's ruling of 2026-09-22,
recorded in charter section 5 under Working Process section 6.

**Dependencies, external.** One engine, behind the feature named for it: `rusqlite` with
its bundled engine, so the store's version is the build's fact rather than the host's,
and with its `serialize` feature, the serialization interface that carries the save
point, pinned by the lock file like every dependency. **The `postgres` client and its
feature are retired** with the service engine, on the operator's ruling of 2026-10-02
reversing #38. `serde_json` for the canonical event JSON the ingest reads. `nix` for the
preload door's credential check and for the descriptor handling both doors, the room
and the save point's descriptor require. `sha2` for the save point's check and digest,
under section 6's election that the check and the digest are the code act's. Nothing
else: no async runtime, no logging crate, no HTTP, per the corpus's standing refusals.

## 2. The process and its territory

The member runs under its own account, owning one subdirectory in the
operator-side territory where the session record lives, per the charter's
custody ruling. **The live store is not in that subdirectory**: it lives in the
member's memory. The subdirectory, the territory's `state/`, is the member's room: it
holds the preload door's name where one stands and **the save points the member
writes**, a new file each and never one rewritten, per the operator's ruling of
2026-10-02 on #58 and `weaver-state-PRD` section 4, and admin, as root, publishes each
finished one into the territory's `save-points/` at the next load or unload or at once
on the operator's `save-point`, under a manifest it keeps there, per `weaver-admin-Spec`
section 6.
The room also holds the changes file (section 3.1).
**The save point a load restores arrives as a descriptor and never as a path**, per
`weaver-admin-Spec` section 6: admin opens the chosen save point in the territory's
`save-points/` for reading, the manifest's latest, which admin's `restore` verb sets by name, and the member
inherits it at its spawn the way it inherits the first door's end. Where no save point
stands, the manifest naming none, the descriptor is absent, which is an agent's first
load, and the member stands empty, per section 3; a manifest whose latest file is gone
refuses the load, per `weaver-admin-Spec` section 4. **The descriptor's number is 4**, beside
the first door's 3, a fixed convention between this crate and admin elected by the
save-point act of 2026-10-05, and it is probed before it is adopted, by the rule below
and before this process opens anything of its own, a regular file open for reading: a
number holding nothing is the first load, and a number holding anything else is a fault
the member refuses to start on. **The descriptor is the one way a save point reaches
the holdings**: the live `restore` ask, which read the room by name, is retired on the
operator's ruling of 2026-10-08 on #99, a restore being a reload of state made only at a
load, and the live restore belongs to A5 with the decode seam's `Reopen`. **The room is
opened once by its path and held as a directory descriptor for the member's life**: every
save point is written relative to it and never by a path, and the `grants` ask reads its
boundary through it. **Admin's vector carries no flag**: it is the territory
and, under a diagnostic binding, the preload name, per `weaver-admin-Spec` section 6.
The engine flag and the service engine's three flags left it with that engine, and the
member's parse of that vector refuses any flag. The member also reads a first argument
`--mode=serving|seed|diagnostic` (`src/member/entry.rs`), which admin's live launch
does not pass.

The first door's end arrives with the process, per the operator's ruling of 2026-08-26:
admin creates the pair at the spawn and this member inherits its end, so the peer is
authenticated by possession and no credential is judged on this door, the one party that
can hold the other end being the one the enter handed it to. The end's number is 3, a
fixed convention between this crate and admin rather than a value the vector carries, so the vector is the territory and the preload path alone, with no
flag, per `weaver-admin-Spec` section 6.
**The number is probed before it is adopted**: the member reads the number's socket type
and refuses, with a named fault, a number holding no stream socket, because a hand-run
process holds whatever its shell left there and an adoption would read it as seam
traffic and close it on exit. The probe borrows and owns nothing, so the refusal closes
nothing that is not this process's own. The preload door's name arrives on the vector under a
diagnostic binding alone, the record restore of issue #432 retiring on the operator's
rulings of 2026-10-02 on #58, this member binding whatever name it is given and none it
is not, and binds under this member's own territory, the credential judgment of section
4 unchanged on it.

**The run lock's description arrives with the process too, and the member keeps it for
its life**, per `weaver-admin-Spec` section 3 on the Planner's ruling of 2026-10-03 on
#72: admin takes the run lock before it forks anything, and the member, like the worker,
inherits that open file description at descriptor 9, the number `weaver-admin-Spec`
section 3 fixes for every constituent, so the agent counts as running while the member
lives, and a load killed before its worker starts leaves the member findable by the
next. **The member marks that descriptor close-on-exec as its first act and never closes
it or passes it on**: it reads nothing through it and writes nothing, holding it being
the whole of its use, and it closes no descriptor it was not told about, so no sweep of
unknown numbers can drop it. Where the number holds no descriptor, a hand-run member's
case, there is nothing to keep and the member serves as it would, naming the absence on
its standard error so it is never silent.

A binary built without a compiled store engine performs the run-lock first act,
then reports StoreUnavailable on standard error and exits unsuccessfully. An absent
run-lock descriptor still produces the existing notice before the engine fault.
Failure in run-lock handling itself retains its existing refusal. The no-engine
refusal precedes argument validation, including usage errors, in every start mode.
It reads no first-door input, adopts no save-point image, opens or cleans no room,
and stands no preload door. SQLite remains an optional build feature under the
[operator's ruling of 2026-10-22][no-engine-ruling].

## 3. The store

**The store is a port and one engine stands behind it, per the operator's ruling of
2026-10-02 on issue #1.** `src/store.rs` declares `Store`, the port: land a distillate
whole, build the elected indexes, retire a preloaded session, answer the asks, judge and
adopt a save point's image, and yield the image, schema and position a save point is
written from. The ingest and serve of section 4 speak to the
port and never to an engine, so the seam's traffic is the same whatever answers it.
**One engine stands**, `Sqlite`, an embedded database opened in memory in this process,
one database and never more, with no file of its own, no server, no network and no
pool. Its holdings reach the disk only as a save point, per the clause below. **The
service engine, `Postgres`, is retired** with its module, its feature and its suites,
the ruling of 2026-09-04 that elected it being reversed, per the charter's section 4.
**The store sits behind `weaver-coordinator-state-contract`, the embedded engine is this
local-first deployment's implementation of it, and another deployment may implement
the same contract with another engine**, on the operator's ruling of 2026-10-05 (#86).
The port is the one place a query language is spelled, and a further engine is an
implementation of the port in its own act.

**The changes file of section 3.1 is a second way holdings reach the drive.** The engine
is still opened in memory, with no file of its own.

```graph
node: state-store-is-a-port
kind: assertion
tag: review

edge: asserts
from: weaver-state
to: state-store-is-a-port
```

**Two tables, and the shape is provisional with a stated trigger.** The
distillate lands as an event row and its elected pairs:

```sql
CREATE TABLE IF NOT EXISTS event (
    id       INTEGER PRIMARY KEY,
    session  TEXT NOT NULL,
    run      TEXT NOT NULL,
    turn     TEXT,
    kind     TEXT NOT NULL,
    sequence INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS field (
    event_id INTEGER NOT NULL REFERENCES event(id),
    key      TEXT NOT NULL,
    value    TEXT NOT NULL
);
```

The envelope's five ride the event row, `turn` nullable because the record carries
turnless events, and every elected pair is a field row holding the key path and the
value as the canonical JSON spelled it. **`id` is the landing ordinal**, on the
operator's ruling of 2026-12-09 that state "records the order it admits writes in, as
a sequence the trace can replay, even while only one writer exists." The member lands
rows one at a time, and the engine gives each new row an `id` above every row it
holds, so among the rows held at any moment `id` order is landing order, as the asks
that answer in landing order already read it (section 4). **It orders and does not
name**: a row deleted from the top, as retiring a preloaded session deletes rows, can
have its number given to the next row, and a restore returns to the numbers its image
held. So the `read` answer names a write by its `run` and `sequence`, which no other
event shares, and carries `id` as `landed`, the write's place in the holdings it was
read from (`weaver-coordinator-state-contract` section 2). **The table does not change**,
so no save point's schema moves. Whether one write is in another's view is the loop's
policy and not this store's: the ordinal clerks the order and decides nothing. This is
the simplest shape that keeps custody whole and every row attributable, and it is
elected against the ingest alone on purpose: the serve surface is unshaped, so a shape
optimized for queries nobody has asked would be optimizing a guess. **The trigger is
the serve act**: when the first asker's shapes land, this election is reconsidered
against real asks, and a build that has served real asks without reconsidering has an
open election reading as a settled one. **The trigger fired 2026-08-19 with the shape
ask, and the election stands.** The first real ask groups the event table by run and
kind, which the two-table shape answers in one pass over rows a session keeps in the
low thousands, at a cadence of one ask per run's opening, so a query-side reshaping
would buy nothing measurable and the provisional shape is kept on that ground. No
index is added for it, by the same arithmetic. The next ask that arrives reopens the
question under the same clause.

**The election is reopened 2026-09-29 and a typed landing joins the two
tables**, on the operator's ruling of that date that the trace's payload is
typed where it is read rather than in the record. The asks standing since the
shape ask read what the typing reaches: the recall and the identity serve the
message kinds, the replay serves the measurement beside them, and the
context-management loop and the coordinator loop's enter read those answers as
messages. The two tables stand unchanged and four join them:

```sql
CREATE TABLE IF NOT EXISTS message (
    event_id INTEGER PRIMARY KEY REFERENCES event(id),
    role     TEXT,
    parts    INTEGER
);
CREATE TABLE IF NOT EXISTS part (
    event_id  INTEGER NOT NULL REFERENCES event(id),
    ordinal   INTEGER NOT NULL,
    block     TEXT NOT NULL,
    text      TEXT,
    name      TEXT,
    arguments TEXT,
    content   TEXT
);
CREATE TABLE IF NOT EXISTS measurement (
    event_id   INTEGER PRIMARY KEY REFERENCES event(id),
    perplexity REAL,
    entropies  INTEGER,
    surprisals INTEGER
);
CREATE TABLE IF NOT EXISTS series (
    event_id INTEGER NOT NULL REFERENCES event(id),
    member   TEXT NOT NULL,
    ordinal  INTEGER NOT NULL,
    value    REAL NOT NULL
);
```

**The `turn` table is a store table, one row per turn**, on the operator's ruling of
2026-12-16 at 18:43 UTC: it holds each turn's two keys, its channel and its
conversation, and its loop. **It is a store table, not a declared table**: the store
stands it at open beside `event` and `field`, no schema file declares it, and a file
never takes its name (`weaver-types-Spec` section 2.1). `event`, `field`, `message` and
`part` do not change.

```sql
CREATE TABLE IF NOT EXISTS turn (
    run          TEXT NOT NULL,
    turn         TEXT NOT NULL,
    event_id     INTEGER NOT NULL REFERENCES event(id),
    channel      INTEGER,
    dialer       INTEGER,
    conversation TEXT,
    loop         TEXT,
    PRIMARY KEY (run, turn)
);
```

**A `turn` row lands with each `turn.started` that carries `conversation`**, in the same
transaction as the event row, from the payload's `source`, `loop` and `conversation`,
which the tee carries under every election (`weaver-trace-Spec` sections 3 and 11).
`channel` is `source.route`, the matched route's `position`. `dialer` is
`source.dialer`. `conversation` is the one the request named, or else the channel's
current conversation as the operator set it when the turn started, and `loop` is the
loop's name. **A `turn.started` without `source`, which every build below the loop
contract's version 7 writes, lands `channel`, `dialer` and `loop` null.** The table
holds no `person`: a rule of the operator's may copy it to a declared table
(`state-management-spec-16`). `conversation` is null on a channel with no conversation
set, and `channel`, `dialer`, `conversation` and `loop` are null on Loop 0's own turn,
which no source opened. **A `turn.started` without `conversation` lands no row**: it was
written before the table stood (`weaver-trace-Spec` section 3), so the record's own
marker decides, and no row is ever derived from an older event. So every history row
reaches its turn's channel and conversation through `(run, turn)`, and a turnless event
has neither. **The row rebuilds from the record alone**, from its `turn.started` by the
same marker: its keys `run` and `turn` and its values `channel`, `dialer`,
`conversation` and `loop`, so a rebuild stands what a restore holds, a save point taken
before the table included: its turns' records carry no `conversation`, and it restores
with an empty `turn` (section 4). `event_id` is not rebuilt: it is the store's own row
number of the event, which turns on the election and on earlier retirements. **The save
point carries `turn`**, on the operator's ruling of 2026-12-16 at 18:43 UTC, since a
save point is the whole database serialized. **The current conversation of each channel
is not a store row**: it is admin's setting, kept in the territory, and on the record as
`conversation.set` (`weaver-admin-Spec` section 4, `weaver-trace-Spec` section 3). A
restore empties it, as every act that may change the routes does.

**What lands typed is what
the seam's vocabulary names**, per `weaver-coordinator-state-contract`'s Vocabulary
clause. A message kind's `role` and `content` are read through the floor's
message model, `weaver_traits::Role` and `weaver_traits::ContentBlock`: the role
lands as the floor spells it, the content as a count of its blocks on the
`message` row, and each block as a `part` row carrying the floor's tag in
`block` and the columns its variant fills, `text` for a text block, `name` and
`arguments` for a tool call, `content` for a tool result. A measurement's
`perplexity`, `entropies` and `surprisals` are read member by member as the SPU
renders them, `weaver-spu-Spec` section 6 authoritative, and this crate defines
no measurement type: the perplexity is a double on the `measurement` row, and
each series is its length on that row with its readings as `series` rows in
decode order. **An absent member has no row, or a null column on a row a
sibling stood on, and never a zero**, so section 6's absent-not-empty property
of the SPU survives the landing: a measurement that crossed with no perplexity
holds a null and serves no perplexity member.

**A member lands typed only where its rows render back to the bytes that crossed, and
where every engine can hold the value.** `typed::split` renders each typed fragment
through the renderer every answer uses and compares it with the pair, and a value that
does not decode as its named type, or decodes and renders differently, lands as a
`field` row instead. So a typed row cannot serve a spelling the record did not hold, and
the contract's served-as-it-crossed clause holds by construction. A decoded string
carrying U+0000 lands verbatim too, in any string the message model holds, a rule the
retired service engine's `TEXT` forced and that stands unchanged until an act that
moves these tables re-elects it. A block the floor adds after
this build, or a named member the SPU spells some other way, lands whole and verbatim
rather than typed in part or refused. The canonical form spells each value one way, so
what the tee sends from a record types where the vocabulary names it unless a string in
it carries U+0000, and the other fallbacks are reached only by frames the tee does not
produce.

**A pair lands one way and never both.** The `field` row and the typed rows
never hold one pair twice, so the elected index over `field` for a path that
lands typed indexes the fallback alone. The typed tables carry standing indexes
on their event keys, `part (event_id, ordinal)` and `series (event_id, member,
ordinal)`, built with the schema at open rather than from the election, because
what lands typed is the vocabulary's to name and not the load's. A store opened
before this election gains the four tables empty and serves its earlier rows
from `field` as it always did.

**The indexes are built at load from the election the seam's opener
carried**, per the contract's ingest clause: the opener arrives before the
first distillate on every standing of the channel, so a restarted member
rebuilds the identical index set before it holds a single new row. Per the
charter: the
envelope's standing indexes on `(run, turn)` and `(kind, sequence)`, and one
index per elected key path on `field (key, value)` filtered to that key,
so extension within a session is rows accumulating under standing indexes
and a new election is a new schema, so a new agent, on the operator's rulings of
2026-12-11 that the tee's filter is part of the schema and a changed schema is a new
agent. The engine's automatic
index machinery is not relied on, because an index that appears when a query
happens to want it is a cost landing mid-serve rather than at load.

```graph
node: state-indexes-built-at-load
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-indexes-built-at-load
```

**An elected index is named from its key path, and a name that cannot be made
is a refusal.** Two elected paths never share a name, so a later load's
differing election never falls silently under `CREATE INDEX IF NOT EXISTS`
beneath an earlier load's, which is the whole reason the name is derived from
the path rather than from the key's position in the election. Where an engine's
identifier limit cannot hold a path's name the load refuses the election with a
named fault, because building the subset that fits is the same silent loss read
from the other end. The encoding is the code act's under this election. **The
ceiling belongs to the engine and so does the encoding**, and sqlite sets no
identifier limit, so the refusal stands for an engine a later act integrates rather
than for this one.

**The typed tables are loop opinions the store holds until an act moves them**, per the
operator's ruling of 2026-10-02 on issue #1. The `message`, `part`, `measurement` and
`series` tables above, and the selection rules section 4's recall and identity carry,
the message kinds the recall reads and the newest run the identity answers from, were
each elected against a real ask, and each is a judgment about what a turn needs rather
than a mechanic of keeping. They stay the store's, held and served as this section and
section 4 state, until an act moves them, the asks that serve them moving with them
under the contract's change protocol. **The neutral substrate stays**: the `event` and
`field` tables carry the envelope and the elected pairs with no opinion in either, and
every table the laid schema declares stands beside them rather than in their place.

**The schema is the agent's laid schema**, on the operator's rulings of 2026-12-11 that
the agent owns its schema and nothing on the agent's side changes it, and that a changed
schema is a new agent. Weaver Web writes the schema file, admin lays it into the agent's
territory and carries it on the enter (`weaver-admin-Spec` section 4), and the
coordinator loop carries it in the opener, per `weaver-coordinator-state-contract`
section 2, so a restarted member stands the identical schema with its reopened channel
exactly as it builds the identical indexes. **The store stands each declared table
beside `event` and `field` at open, as a `STRICT` table**, as the schema file of
`weaver-types-Spec` section 2.1 declares it: the table under its name, its key the
`PRIMARY KEY` (one column, or two as `PRIMARY KEY ("<a>", "<b>")` in the order the file
names them, which for the nine tables is the order `weaver-types-Spec` section 2.1 fixes
and the parse holds), a `text` column `TEXT`, an `integer` column `INTEGER`, a `boolean`
column `INTEGER` with `CHECK (<col> IN (0, 1))`, holding 1 for true and 0 for false, a
`json` column `TEXT` with `CHECK (json_valid(<col>))`, holding the value's compact
spelling under the write grammar, and a `required` column `NOT NULL`. **The table
enforces its column types itself**, so a value its column cannot hold is refused by the
store and not only by admin's judgment at Install state (`weaver-admin-Spec` section 4):
`STRICT` refuses a value the column's type cannot hold without loss, the first check
refuses a `boolean` other than 0 and 1, and the second refuses text that is not
well-formed JSON. A null passes both checks, and `NOT NULL` alone refuses it where the
column is required. An `integer` or `boolean` key of one column is the table's rowid,
which the engine assigns where none is bound, past `NOT NULL`, so the member refuses a
row holding no key, absent or null, before the insert, **except a named append's or a
prepared add's**, whose table's integer key no caller hands over and the store assigns
on purpose (section 3, the named append). The rowid takes an integer alone and the
engine answers any other value with a type mismatch, no constraint's refusal, so the
member also refuses, before the insert, an `integer` key that is not a JSON integer and
a `boolean` key that is neither a JSON boolean nor an integer: each answers
`LandingRefused`, never a store's failure. `STRICT` converts a value it can hold without
loss, the text `7` in an `integer` column among them, so admin's judgment of each
value's JSON type stays the exact rule and the table is the floor under it. The two
checks are the store's spelling of the file's types and not check expressions of the
file's, which the grammar holds none of. The store builds and enforces the schema and
holds no opinion about it, so a schema is never this crate's to write, repair or extend,
and nothing on the agent's side changes it: a changed schema is a new agent, so the
store migrates nothing and rebuilds no holdings under another schema. The one exception
is the store's own `turn` table, which a save point taken before it lacks: the adoption
stands it empty (section 4), so that save point restores with an empty `turn` and its
history carries no keys. Its rows are never derived from the older events. **The member
proves each named query at open**: on a scratch connection standing the schema, it
prepares the query's `sql` under an authorizer (`sqlite3_set_authorizer`) that allows
the `SQLITE_SELECT` and `SQLITE_RECURSIVE` actions, `SQLITE_FUNCTION` for every function
but those the live connection refuses (`rtreecheck`, which reads a table by its
argument, and `load_extension`, which the store's connection never enables, so a query
calling it would prove and then fail on every call), allows `SQLITE_READ` only of a
table the laid schema declares and does not hide (`access`, below), a search index of
such a table (below), the eponymous `json_each` and `json_tree`, and, on the operator's
ruling of 2026-12-16 at 18:43 UTC, the store's `turn`, `event`, `message` and `part`
across every session the store holds (the standing asks keep the opener's bound, and a
named query alone reads past it), and denies every other action and every other read, a
read of the store's other tables (`field`, `measurement`, `series` and the rest) and of
the engine's own (`sqlite_schema`, `sqlite_sequence`, `sqlite_stat*`) among them. The
engine raises `SQLITE_RECURSIVE` for every `WITH RECURSIVE`, so a recursive common table
expression over declared tables proves, a laid query walking a declared table's
hierarchy, and the engine raises no `SQLITE_READ` for a column of a common table
expression or a subquery, only for the tables beneath it. The table-valued functions
`json_each` and `json_tree` are admitted as `SQLITE_READ`, the engine raising their
columns' reads as reads of a table of that name, and a scalar function beside them, such
as `json_extract`, as `SQLITE_FUNCTION`. **The read allowed by name closes SQLite's
`pragma_*` eponymous virtual tables** (`pragma_table_info`, `pragma_database_list`,
`pragma_compile_options` and the rest): the engine raises their columns' reads as reads
of a table of that name, and the `PRAGMA` inside one runs only when the statement steps,
so a proof that denied `SQLITE_PRAGMA` and allowed every read would pass it. The member
refuses the query where it does not prepare as exactly one statement, where the
authorizer denied an action or a read, where `sqlite3_stmt_readonly` reports that it
writes, where `sqlite3_stmt_isexplain` is non-zero, or where the parameters it names are
not exactly the declared ones, each spelled `:name`. **The member reads each parameter
by `sqlite3_bind_parameter_name`**, its prefix included, and refuses a query holding an
anonymous `?`, a numbered `?N`, an `@name` or a `$name`, so no parameter is left unbound
to read as a null. **The member finds each result column's origin at the proof**, by
`sqlite3_column_table_name` and `sqlite3_column_origin_name`, and marks a result column
that is a declared table's `json` column read as it is, whose values the `query` ask
splices raw (section 4). The engine names a compound `SELECT`'s column by its leftmost
arm's origin, so the mark is not proof that every value came from a `json` column, and
section 4 judges each value it splices. Both need the engine built with column metadata
(`SQLITE_ENABLE_COLUMN_METADATA`), which the member's build turns on. A result column
whose origin is no table's, a table-valued function's column among them, is no declared
`json` column and is not marked. **The read-only report alone does not make a statement
a `SELECT`**: `sqlite3_stmt_readonly` is true for `ATTACH`, `DETACH`, `BEGIN` and
`SAVEPOINT`, which change the connection without writing a table, and for a `PRAGMA`
that only reads. The authorizer refuses each of them by its action, and an `EXPLAIN` of
a `SELECT`, whose actions are the `SELECT`'s own, is refused by
`sqlite3_stmt_isexplain`. A refused query, like a schema the member cannot stand whole,
refuses the opener and never stands in part: the member proves every query before it
stands a table, says the query's name and its fault on its standard error and answers
the `restored` ask with the refusal `query-refused: <name>` (section 4), so the load
refuses before the coordinator loop authors `load`. A schema whose bytes do not digest
to the opener's sha256, or that the floor's schema grammar refuses, answers
`schema-refused: file`, and one with a table the engine will not stand answers
`schema-refused: <table>`. No table takes the name `file` (`weaver-types-Spec` section
2.1). A store that fails while the schema stands, a scratch store that does not stand, a
transaction that does not open or commit, or a store full, out of memory, failing its
I/O, corrupt, busy, locked or read-only under a table's creation or a query's
preparation, is no refusal of the schema's: the member exits as it does for every store
fault at open, says the fault on its standard error and answers no `restored`. Every
run, a `Seeding` run included, asks `restored` before `load` (`weaver-coordinator-Spec`
section 6.1), so the refusal stops the load or the install. A member whose laid schema
did not stand also answers no `snapshot`, so no save point is stamped with a laid file
whose tables the holdings lack, whatever asks it. **What a declared table does not admit
has nowhere to land**: the rows a `Seeding` run's turnless `state.write` carries land in
the same transaction as its event and field rows (section 4), so a row the table refuses
rolls the landing back whole, by the transaction rule of section 4, and answers
`LandingRefused`: the trace keeps the event and the store holds nothing of it. Where the
table crosses in several parts, the parts before the refused one landed in their own
transactions and stand, so the table stands in part and no later `snapshot` answers
(below). A loop's `write` never lands in a declared table, a cut the operator approved
on 2026-12-11, and lands in `event` and `field` as before. **An action row's append is
apart from that cut**: on the operator's approval of 2026-12-16 at 01:06 UTC, a
behaviour row may append to a declared table through a named append, a pre-written
`INSERT` proved at open with no update, no delete and no dropped table
(`state-management-spec-15` VB-APPEND), proved at open and landed as the two paragraphs
below and section 4 state. Nothing appends so until that Spec's code act lands. An
appended row is held as the table's rows are, by the save point: one appended since the
latest save point is lost on an unclean stop, and the rebuild below does not restore it.
**The queries held as rows are proved as the rows change**, on the operator's approval
of 2026-12-28 (`state-management-spec-15` VB-QUERIES). Where the laid schema declares
`queries`, the member reads the table's rows when a save point is adopted, when rows of
it land and when it is cleared. It judges them by the floor's `row_queries`, then proves
each text as it proves a query of the schema, on a fresh scratch store and under the
same authorizer, so a row can do nothing such a query cannot. A row that does not prove
changes no table and refuses no adoption, since a run that replaces the rows must stand
over them. It is held by its name, or as `row.<n>` by its place in name order from 0
where its name is no identifier: `restored` answers it, no row of the table is asked,
the good ones neither, and a `snapshot` ask over it writes no save point and is not
answered. **The nine tables of `state-management-spec-15` and `queries` are checked at
open**, as the backstop to admin's `lay-schema`: each one the laid schema declares has
exactly the columns, types, key and `required` flags `weaver-types-Spec` section 2.1
lists, and the eight vocabulary tables stand all or none. The floor's parse holds the
same rule, so a schema the member opens has passed it once already; the member runs the
floor's check again on the parsed file before it stands a table, and a schema that fails
answers `schema-refused: <table>`, naming the first table out of shape, or
`schema-refused: vocabulary` where some of the eight stand and not all. Whether a
serving load's schema declares `routes` is admin's and the coordinator loop's to judge,
not the member's (`weaver-admin-Spec` section 4): a `Seeding` run stands a schema laid
before `routes`, so its agent's state can be read and carried into a new agent.

**Section 3.1 narrows what an unclean stop loses**, the appended rows, the rules' rows
and every other change alike.

**Each named append is proved at open, after the named queries**, on the same scratch
connection standing the schema (`state-management-spec-15` VB-APPEND). The member builds
its one statement from the file's bindings and nothing else: `INSERT INTO "<table>"
("<key>", "<c1>", "<c2>", ...) VALUES (:key, :c1, :c2, ...)`, one parameter per bound
column and one for the key, named after the column and bound by that name, with no
conflict clause, so no `REPLACE`, no `INSERT OR REPLACE` and no upsert can stand. It
prepares that statement under an authorizer that allows `SQLITE_INSERT` of that one
table and nothing else: no `SQLITE_READ`, no `SQLITE_UPDATE`, no `SQLITE_DELETE`, no
`DROP` and no other action. A statement the engine will not prepare under it refuses the
open. **A table taking appends is keyed by the store**: its key is one `integer` column
that no append binds (`weaver-types-Spec` section 2.1), so the member binds it itself:
`NULL`, for which the engine assigns the next rowid, or the number section 4 gives where
a row was removed, and two appends of one turn never collide on a key. The member also
refuses an append whose table is one of the nine, or carries no required `text` `origin`
column the append binds to `origin`, or that binds one column twice, as the backstop to
the parse. **A named query that reads a table some append names must select its `origin`
column**: by the column origins the proof already reads (`sqlite3_column_origin_name`,
above), one of the query's result columns must originate from that table's `origin`. A
query that reads such a table and selects no such column refuses as a query that does
not prove. **That column is for the reader, and the mark is the member's** (section 4):
a compound `SELECT`'s later arm, a join of the table to itself or an aggregate can put
other text under a column whose origin is `origin`, so no answer's trust is read from
it. **The proof records the tables taking appends or rules that each query reads**, from
the authorizer's `SQLITE_READ` actions as the statement prepares, which name every table
the statement reads, in every arm, subquery and common table expression, a column named
or not. A refused append refuses the opener whole, like a refused query: the member says
its name and fault on its standard error and answers `restored` with `append-refused:
<name>` (section 4), so the load refuses before `load` is authored.

**The proof judges a query twice**, on the operator's ruling of 2026-12-28 that some
tables are read by no query. The authorizer is the first judge, and the engine does not
ask it of every column a statement matches. So the member prepares the statement again
on a second scratch store, which holds the history tables, the declared tables a query
may read and their search indexes, and no other table of the store or of the schema. The
engine's own tables, `dbstat` and each `pragma_<name>` among them, are shut there too,
and `json_each` and `json_tree` stand. A statement that names any other does not prepare
there. The member lists the statement's
program on it (`EXPLAIN`, never run) and refuses a statement that opens any table but
those, the engine's catalog and an index's shadow tables among them. The tables the
program opens join those the authorizer named in what the proof records, so the mark
and the rule on `origin` below judge both.

**A table's `access` is held here** (`weaver-types-Spec` section 2.1, the same ruling),
by the one list of tables a query may read. A table marked `hidden` is left out of that
list with its search index, so neither judge passes a query that names either, whether
the schema lays it or a row of `queries` holds it. Each run prepares the proven text
under the authorizer with the same list again, and the run's list for the module's own
tables leaves a hidden table's out too. An append and a rule refuse at open where their
table takes no row. **What the lock does not cover**: the operator and root; the
coordinator loop, which may read a hidden table by the `tables` ask to apply the
operator's rules, an act that is not built; and a text a person writes into a message,
which is history.

**Each prepared write is proved at open, after the named appends**, on the same scratch
connection. The member builds its one statement from the file's `does`, `table` and
`takes` and nothing else:

```sql
INSERT INTO "<table>" ("<c1>", ...) VALUES (:c1, ...)
UPDATE "<table>" SET "<c1>" = :c1, ... WHERE "<k1>" = :k1 AND "<k2>" = :k2
DELETE FROM "<table>" WHERE "<k1>" = :k1 AND "<k2>" = :k2
```

An add inserts the taken columns and the three the coordinator loop fills, and binds a
key the store assigns as an append does; a change sets the
taken columns outside the key and those three, and a remove binds the key. None carries
a conflict clause, and a change and a remove name the whole key, so each reaches one row
at most. The authorizer allows the write's one action on its one table: `SQLITE_INSERT`
for an add; `SQLITE_UPDATE` of the columns it sets, with `SQLITE_READ` of the key's, for
a change; `SQLITE_DELETE`, with the same reads, for a remove; and nothing else. As the
backstop to the parse, the member refuses a write whose table is a fixed one, is not
declared, carries a search index, takes no such write by its `access` or does not fit
it. A refused write refuses the opener whole and answers `restored` with `write-refused:
<name>` (section 4). A table a write names marks its readers' answers as one taking
appends does, and a query that reads it selects its `origin`. **The member holds
each proven write and runs it for a loop's `change_state`** (section 4).

**Each rule is proved at open, after the prepared writes**, the same way
(`state-management-spec-16` TF-RULE): the member builds
`INSERT INTO "<table>" ("<c1>", ...) VALUES (:c1, ...)` from the rule's copies and the
three columns it fills, `event_run`, `event_sequence` and `origin`, with no conflict
clause, and prepares it under the authorizer that allows `SQLITE_INSERT` of that one
table and nothing else. As the backstop to the parse, it refuses a rule whose table is
one of the nine, is an append's or a prepared write's table, is not keyed by one
`integer` column, or lacks
any of the three columns. **A named query that reads a rule's table must select its
`origin` column**, by the same proof as an append's table. A refused rule refuses the
opener whole and answers `restored` with `rule-refused: <name>` (section 4). **The
rules' tables are bounded together**, `RULE_TABLES_BOUND`, 268435456 bytes of copied
values' spellings across every rule's table: the member sums them from the restored
rows at open and by each row it lands, and refuses a row that would pass the sum,
`tables-full` (section 4), so the rules' rows cannot exhaust the member's memory. **The
sum measures each value as its column holds it**, spelled as JSON, at the landing and at
open alike, so a save point and its restore stand the same sum: a decimal string landed
in an `integer` column counts its digits and not its quotes, which the column no longer
holds. A `NULL`, the key and the three filled columns count nothing. A
rule's row is held as an appended row is, by the save point, and one landed since the latest
save point is lost on an unclean stop, and the rebuild below does not restore it in
this act. A rule's rows are a function of the record's lines and the laid schema, so the
declared tables' rebuild, when it lands, stands them by running the rules again
(`state-management-spec-16` TF-RAM).

**A table's search index stands with its table**, on the operator's approval of
2026-12-24 (`weaver-types-Spec` section 2.1, the `search` member). The member stands it
in the tables' transaction, after its table, as the engine's FTS5 table over the
table's rows, an external-content index, which holds the terms and no second copy of
the text: `CREATE VIRTUAL TABLE "<name>" USING fts5("<c1>", ..., content = "<table>",
content_rowid = "<key>", tokenize = 'unicode61')`. The engine stands four shadow tables
beside it, `<name>_data`, `<name>_idx`, `<name>_docsize` and `<name>_config`. FTS5 is
in the engine by the member's build (`SQLITE_ENABLE_FTS5`, which the bundled engine's
build turns on and a test reads from the engine's compile options). An index the
engine will not stand answers `schema-refused: <table>`, its table's name, and as the
backstop to the parse the member refuses the same way an index whose table's key is not
one `integer` column. **The index is a function of its table's rows, and the store
keeps it so**: three triggers on the table, `<name>_ai`, `<name>_ad` and `<name>_au`,
write the index inside whatever statement writes a row. The first inserts the new
row's columns under its key. The second takes a deleted row's terms out by the module's
`delete` command, the one way an external-content index forgets a row, and the third
does both for an update. So a row and its terms land in one transaction or not at all,
and a part the table refuses (above) leaves no term. No statement of the store deletes
or updates a searched table's row yet, and the second and third triggers hold the rule
for the first that does. **No authorizer admits a write to
an index.** The triggers are the store's own statements, and they run inside a landing,
where no authorizer stands (section 4). A named query's authorizer admits no write
(above), and an append's and a rule's admit the `INSERT` of their one table alone, so
a searched table's `INSERT`, whose trigger writes the index, does not prove under
either, which is why neither names a searched table (`weaver-types-Spec` section 2.1).
So no statement the file supplies reaches the module's special commands, each an
`INSERT` naming the index's hidden column of its own name: `delete-all`, `rebuild`,
`optimize`, `integrity-check`, `merge`, `automerge`, `crisismerge`, `usermerge`, `pgsz`,
`hashsize`, `secure-delete`, `deletemerge`, a stored `rank`, and `delete`. The store
itself issues two of them, each for one stated purpose: `delete` in the triggers, and
`rebuild` at an adoption (below). **The proof admits a read of an index by its name,
and of no shadow table**: `<name> MATCH :q`, `snippet`, `highlight` and an order by
`rank` prove, the functions as every function does, and a statement naming a shadow
table is refused as a read the proof denies, so no laid query reads the module's own
records. The module prepares no statement of its own while a query prepares on the
connection that stood the index, which the scratch connection is, so the proof's
authorizer meets the query's actions alone. The index adds no ask, no answer form and
no refusal reason to any seam.

**A save point carries the schema it was taken under**,
its stamp naming the schema file's sha256 beside the catalog's digest, and a load whose
opener carries a different schema is a save point that disagrees, so the load refuses
`schema-mismatch` by the clause below.

**A search index is rebuilt at every adoption and never carried.** A save point is the
whole database serialized (below), so the image holds the index's shadow tables, and
the catalog the stamp digests names the index, its shadow tables and its triggers, so
a save point taken under another index disagrees as one taken under another table
does. But the engine's check of an image, `integrity_check` (below), does not hold an
external-content index to its table's rows: measured on the member's engine, SQLite
3.50.2, an index made stale passes it. So the adoption does, on the scratch copy
(below), after the election's indexes: the member issues each index's `rebuild`,
which empties `<name>_data`, `<name>_idx` and `<name>_docsize`, whatever the image
carried in them, builds them again from the table's rows, and writes the module's
format version in `<name>_config`. **`rebuild` leaves every other row of
`<name>_config` standing**, and the module reads each as a setting when it opens the
index: a stored `rank` changes what an order by `rank` answers, with no error. The
member writes no setting, so in an image it wrote `version` is that table's one row,
measured after landings, deletes, updates, searches and an adoption. **So before the
rebuild the adoption reads each index's `<name>_config` and refuses an image that holds
any row but `version` there**, with the same `restored` refusal as an image the
engine's check fails, the live holdings standing as they were. It refuses and does not
delete, because the row says that something other than the member wrote the image, and
nothing then vouches for the image's rows. The value of `version` needs no judgment:
the module opens no index whose version it cannot read, which refuses the image, and
the rebuild writes the current one. An external-content index has no `<name>_content`,
and an image that holds one, another trigger or any other object disagrees by its
catalog (below). The index a load stands is therefore a function of the rows it stands,
as the election's indexes are, and it is the index the same rows build as they land,
since the triggers write it: a restore and a rebuild of a searched table's rows agree on
every search. The cost is one pass over each searched table's text at a load. **The
shadow tables' statements are the engine's own text**, so an engine release that spells
them otherwise makes an earlier save point of an agent with an index disagree,
`schema-mismatch`, which fails closed, and such an agent's state is then installed
again.

**Durability is the save point's, and the charter is the license.** The derivative's
event and field rows are rebuildable from the record, a declared table's rows held by
the install's save point and not rebuilt in this act (the rebuild below), and the
session never depends on it, per the loss clause, so the live store pays no disk write
per landing: it holds its rows in memory, and the crash cost is what landed since the
latest save point, which the record keeps and no default replays. **A save point is the
whole database serialized**, written as a new file in the member's room when the
coordinator loop asks for one with the contract's `snapshot` ask, at every serving leave
that is not forced and whose tee still stands and on the operator's demand, never under
a diagnostic binding and never on the store's own initiative. **It is stamped with the
trace position it covers**, the run and the sequence of the last distillate landed in it
and the last turn that run's holdings carry, and with a check over its own bytes, so a
save point written in part or damaged since reads as corrupt rather than as holdings,
and its finished name is given only once the write is whole, so a torn write leaves no
file under a finished name. **The layout, the name, the check and the digest are the
save-point act's elections of 2026-10-05**, closing section 6's cell. A save point is
three parts in one file: a stamp line, a check line, and the engine's image. The stamp
line is one JSON object carrying exactly nine members, the format's version, the run,
sequence and turn, the digest of the schema text the image stands under, `schema-file`,
the sha256 of the laid schema file the image was taken under, the sha256 of no bytes
where the member stands under no schema, a diagnostic member's and the preload door's
alike, since an empty schema file declares what no schema stands, which joins the stamp
at the format's version 2 on the operator's rulings of 2026-12-11, `files`, which joins
at version 3, the image's length, and `taken`, which carries exactly three, the writing
process, that process's own count of save points taken, which it never repeats, and the
wall clock, a string of decimal digits that fit an unsigned 64-bit count of nanoseconds
since the epoch, which together tell two save points of one position apart whatever the
clock does; a stamp line with a member absent, extra or of another type is not this
format and is refused before any digest or name is computed from it, and so is a wall
clock past what a clock can be, the rule every reader of this format holds alike. **The
run and the schema are bounded**, on the operator's ruling of 2026-10-08 on #1: the run
is at most 128 bytes, each printable ASCII, and the schema digest and `schema-file` are
each exactly 64 lowercase hex, so no reader holds a string of the stamp the size of the
file, and a stamp outside either is refused as one of another type is; the workspace's
save-point corpus carries a case of each. **`files` names the agent's files that go with
the state**: it is the SHA-256 of a list of them, whose format is
`weaver-shell-con-Spec` section 11, as 64 lowercase hex, or `null`, and it is what the
`snapshot` ask named. The member writes version 3 alone. **A save point of version 2 is
still read**: it carries the other eight members exactly, names no files, and keeps the
digest of its bytes. The check line names sha256 over the stamp line, its newline and
the image, so a stamp altered, an image flipped or a file torn short all read as
corrupt. The digest is sha256 over the whole file and the name is the digest with the
suffix `.save-point`, so two save points with different bytes never share a name and two
`snapshot` asks on unchanged holdings, differing in `taken`, give two files by
construction; **the published name admin gives it is computable from the same bytes**,
`<YYYYMMDDTHHMMSSZ>-<digest>.save-point`, the stamp's `taken.wall_ns` rendered in UTC to
the second before the digest, per `weaver-admin-Spec` section 6 on the operator's ruling
of 2026-10-06 on #1, so either name is checked against the file and never trusted. **A
whole write earns its finished name by a link, and only once the coordinator loop has
acknowledged it**, on the same ruling (A3.0 item 4): the bytes go to a part name created
exclusively, dotted so publication never reads it, are synced, and the `snapshot` answer
names the finished name the file will take; the link under the finished name, refusing
an existing entry where a rename would replace it so no path writes over a file, is made
only on the coordinator loop's `acknowledge` of that answer, per
`weaver-coordinator-state-contract` section 2, and answered `finished`; a failed write,
or an acknowledgement that never arrives, leaves no file under a finished name, the part
removed on the failure, at the member's exit, or by the next `snapshot`, so the room
holds at most one part and an unacknowledged save point is never published. **A save
point is at most one gibibyte**, 1073741824 bytes of rendered file, on the operator's
ruling of 2026-10-08 that both readers enforce the bound admin's inventory holds: a
`snapshot` whose save point would exceed it answers nothing, the reason said on the
member's standard error, and leaves no part, so the coordinator loop's bound converts
the silence as it does any failed write. **No save point is taken over a landing the
store failed** (the operator's ruling of 2026-10-08 on #99): a distillate whose landing
fails on a fault of the store itself, the engine full or past its size limit, an I/O
fault or damage, rolls back whole, so the holdings lack what the trace holds; the
failure is said on standard error as a `state_fault` line, never dropped, and every
later `snapshot` of that member answers nothing, so the leave refuses
`SavePointNotTaken` and the operator forces, the next load recording the reset. **A row
a declared table refuses is not one**: its landing rolls back by the table's own
constraint, the designed outcome of the laid schema above, and it notes nothing and
poisons no later save point. **A declared table's part is the exception**: the parts
before it stand, so the install stands in part (section 4), and the member says the
refusal as a `state_fault` line and holds it as it holds a failed landing, every later
`snapshot` of that member answering nothing. **An adopted image grows as a first run's
store does**: the engine's in-memory file for a deserialized database is capped at one
gibibyte, which a store stood empty never meets, so after every deserialize at an
adoption the member lifts that cap to the largest the engine admits, and the save
point's bound stays the one ceiling. **The schema the stamp names is the store's own**:
every object of the catalog with its statement, in a fixed order, the declared tables
and the election's generated indexes, `CREATE INDEX field_elected_<hex of the key path>
ON field (key, value) WHERE key = '<the key path>'`, among them, on the operator's
ruling of 2026-10-05 on #1 and the operator's ruling of 2026-12-11 that the tee's filter
is part of the schema, so a save point taken under another election is a save point that
disagrees. The schema compared at a load is the one the store stands at open from the
opener's laid schema, and the stamp's `schema-file` must equal the sha256 of the laid
schema the opener carried. **The one rule of adoption**, on that ruling and the
operator's ruling of 2026-10-06 on #1 that a restore is a reload of the agent's state
and never a patch into a running session: everything the member proves about an image
and everything it derives from it, the schema, the position and the index set, is
computed on a scratch copy; the live connection is touched exactly once, last; and a
failure anywhere leaves the holdings as they stood and the `restored` ask answering the
refusal. So the engine, which adopts lazily and faults on first use, deserializes the
image on a scratch connection, refuses an image in another text encoding than UTF-8,
requires the engine's `integrity_check` to pass and the event table to stand, reads the
image's own catalog and last landing and refuses a stamp that disagrees with either
fact, **stands an empty `turn` table in an image taken before it**, on the planning
seat's note of 2026-12-16 (an image whose catalog is this crate's earlier one, lacking
only `turn`, judged against its stamp as taken, before the table is added), refuses an
image whose catalog, the election's indexes included, is not the schema this load
stands, so the index set after adoption is exactly this load's, and only then swaps the
finished image in whole. **The encoding is judged because the scratch copy cannot show
it.** The live connection holds a table, so its encoding is fixed, and it reads no image
in UTF-16. A new scratch connection takes the encoding of the image: measured, such an
image passed every other judgment, and the store it was swapped into answered nothing
after. The judgment reads the image's header, bytes 56 to 59, and admits UTF-8's 1
alone, which every image the member writes holds. A load's handed save point, one an
operator's `restore` named among them, is the one way an image enters this store, and
the preload door lands a record's lines and takes no image. **The check is
`integrity_check` and not `quick_check`**, because the first looks up each row in every
index of its table, those the engine makes for a key (`sqlite_autoindex_<table>_<n>`)
among them, and the second counts a whole index's entries. So `quick_check` passes an
image with one altered entry, or with an entry that names another row, and a lookup by
that key then misses its row in silence. **An index that disagrees refuses the image and
is not repaired**: to build every index again costs less on a store of many small rows,
but it seats an image that the member did not write, or that was damaged, and says
nothing, and nothing tells whether the entry or the row was altered. One disagreement
passes the check: an entry too many in a partial index, which the engine does not count.
The election's indexes are this store's only partial ones, and the adoption drops and
builds them, so no such entry is seated. The check runs once, at the judgment, and the
commit runs none (the operator's ruling of 2026-10-08 on #99). **Measured** in a release
build, in processor time: the check takes 0.16 seconds on an image of 102 MB, the
documentation corpus, where `quick_check` takes the same, 1.6 seconds on one of 1.07 GB
of the same text, and 8.7 seconds on one of 1.05 GB that holds 4.7 million small events,
where `quick_check` takes 1.4 and a build of every index 5.3. The judgment and the
adoption of that last image take 13 seconds together, inside the 120 the coordinator
loop waits for the `restored` answer (`weaver-coordinator-Spec` section 6.1). **A value
the stamp cannot represent refuses the image and never defaults**: a sequence below
zero, which the ingest refuses at the landing as the canonical form never spells one, or
a turn key that is not `t-<n>`, is holdings this member never landed, and a stamp
reading zero over them would pass with a false lineage. **One save point has one name**:
the room writes a save point only under its own name, the digest with the suffix, so the
name an answer or the `save_point` event carries is the digest's by construction. **A
stamp the readers would refuse is never written** (#99): the run id, the schema digest
and `schema-file` are held to the parse's own bounds before any part is created, so
every finished file is one this member's parse and admin's judgment admit. **An empty
store has no position**, and what a save point taken of one is stamped with is the
save-point act's provisional election, no run and sequence zero, pending the operator's
ruling on the carried item r4170886146 in A3.0, the member learning no run until a
distillate lands.

**Between save points each change also reaches the drive**, and a load after a crash
lands it again (section 3.1).

**A load restores a save point and replays no tail.** At the spawn the member reads the
save point through the descriptor and checks it; once the opener lands it judges the
image against the opener and seats it, holding the stamp, per the operator's rulings of
2026-10-02 on #58. After an unclean stop that is the latest published save point, and
the coordinator loop records the reset on the trace, so a rebuild honours it, and
nothing the record holds past the stamp lands by default. **A save point whose bytes
fail does not load**: admin judges its check and stamp at the inventory, per
`weaver-admin-Spec` section 4, and refuses the load, and one that reaches the member
anyway refuses the member's start, per section 2. **A save point that disagrees with the
opener's schema is refused on the `restored` ask**: the member holds the restore's
outcome from the opener on, and answers the enter's `restored` ask of the contract's
section 2 with the restored lineage or with a refusal naming the schema mismatch, so the
coordinator loop refuses the enter before it authors `load` and no `load` event claims a
lineage the holdings did not come from. The operator names another save point through
admin's `restore` verb or rebuilds one. **Where the descriptor is absent the member
stands empty**, which is an agent's first load. **A rebuild from the trace is the
offline save-point builder's**, per `weaver-state-PRD` section 3 and the operator's
ruling of 2026-10-02 on #58: the builder lands the record through the preload door of
section 4 by the same path as every other landing, honouring every reset the record
names, and writes a save point the next load restores. **A rebuild reproduces the event
and field rows of the kinds that change no table, and no declared table's rows in this
act**: the schema file's bytes are not on the record, whose `load` names only their
`sha256`, `version` and `origin` (`weaver-trace-Spec` section 3), and the preload door
does not carry them (section 4), so the builder stands no declared table. A record whose
loads name a schema rebuilds its event and field rows, and the typed rows they land, and
the builder says on its standard error that it rebuilt no declared table. Its save point
stands no declared table either. **A `state.append`, a `state.change` and a
`state.remove` are not run again on the tables**, and since each lands with its row or
not at all, the member drops the line whole, its event row with it (section 4, the
preload door). So a serving load under the laid schema refuses it `schema-mismatch`
(above): **under a laid schema the builder, which is still to be built, writes no save
point a serving load restores until the preload seam carries the schema**, and until
then a lost save point is not recovered from the record for such an agent. Bringing the
schema to the preload seam, and with it the declared tables' rows, is a later act's,
reaching WeaverAnalysis. A record whose `load` events name more than one schema sha256
is refused whole: a changed schema is a new agent (the operator's ruling of 2026-12-11),
so such a record is not one agent's. **The count reads every serving and `Seeding`
`load`**: a `load` under a diagnostic binding is not counted, a diagnostic run authoring
none (`weaver-admin-coordinator-contract` section 3), and a serving or `Seeding` `load`
that names no `schema`, one written before this act, counts as a value of its own. So a
record mixing such a `load` with loads that name a schema is refused whole, and a record
whose loads name none anywhere is outside this act, since an agent made before it is
recreated (no old layout is carried forward, the operator's ruling of 2026-10-08). The
count needs no schema bytes, only the `sha256` each `load` names. The count is the
builder's, as the rebuild is, and lands in the builder's act. **The rebuild follows the
lineage the record names**, so a restore and a rebuild agree wherever a load restored
something other than everything before it, an install's replacement among them
(`weaver-admin-Spec` section 4, the operator's ruling of 2026-12-10 that a seed replaces
all of state): the holdings at a position are those the `load` opening its run held,
then that run's own distillates up to the position. A `load` whose `lineage` names a
save point held what the record holds at that save point's position, its `run` and
`sequence`, found the same way, and a `load` with no `lineage` held nothing
(`weaver-trace-Spec` section 3). A prompt-form or state-form `Seeding` run's `load`
carries no `lineage`, since such an install restores no save point, so a key a loop
wrote before an install, and the install did not carry, stays out of the rebuilt
holdings, as it is out of the install's save point. A tables-form `Seeding` run's `load`
names the save point it restored as `lineage`, spelled as a serving load's
(`weaver-admin-operator-contract` section 8.18), so the rebuild holds that save point's
holdings, then the run's `state.clear` and its turnless writes, and keeps every event,
entry and the prompt, as the install keeps them. A save point from before the install
that a later load names at a restore brings its own holdings back, as the restore does.
A run on no load's chain, an install refused before its save point among them, lands
nothing. The chain needs no kind or event beyond what `load` already carries. **The
rebuild of a declared table's rows from the record is written in this section when it
lands**, and `weaver-coordinator-state-contract` section 2 cites it then: it reads the
install's turnless writes, each `state.clear`, `state.append`, `state.change` and
`state.remove` (`weaver-trace-Spec` section 3), which the tee carries whole whatever the
election, so the record holds what such a rebuild needs, and runs the laid schema's
rules over every line, whose members the record holds whole (`state-management-spec-16`
TF-RAM). A restore and a rebuild to the same position arrive at the same holdings by
construction, save the declared tables' rows, which the rebuild does not stand in this
act, and the one exception section 4 names, a `state.write` under a preload election
that does not carry both its `key` and its `value`, and section 5 names the instrument
that holds them equal. Which party runs the builder before a serving load whose record
holds events and no save point stands is section 6's to elect.

**After a crash the load then lands the changes file over the save point** (section
3.1). The holdings are then more than the save point that the `load` event's `lineage`
names, and the same event says in `changes` whose changes were landed and how many. A
rebuild from the record that follows a `load` back to its save point adds those changes,
or it leaves out turns that the agent holds.

### 3.1 The changes file

**On the operator's approval of 2026-12-29, state's changes reach the drive while the
agent runs.** The state member does what this section says where its opener asks for it,
by the member `changes` (`weaver-coordinator-state-contract` section 3). Admin decides
whether to land (`weaver-admin-Spec` section 4), and a serving run always keeps.

**Memory first, then one queue.** A change lands in the state member's memory as
section 4 states. Then the change itself, as it came to state, which is the line the
tee brought, joins one queue. One writer thread in the state member empties the queue
to one file, the changes file, and syncs it. Nothing in the agent waits for the writer.
Queries read memory alone, and the drive is never read during a turn. Only the change
is written, never the whole state again. The writer judges nothing: it writes what
landed, and a change that did not land joins no queue.

**One wait stands, once for each file: its making**, until the file's head and its name
are synced. **A run's first file is made before the member answers `restored`**, for
which the coordinator loop waits 120 seconds, so no question of two seconds stands
behind a slow drive. A question behind the run's first change did until 2026-12-30: on
that day a folder's sync took two seconds, `grants` went unanswered, and the load was
refused. **The first change after a save point taken while the agent runs still waits**
for its file, and what is asked of the state member meanwhile waits with it. Measured on
2026-12-29 on a virtual machine's virtual disk: about 7 ms, and 32 ms the slowest of
120. A slow drive makes it as long as its syncs take, which can be seconds.

**The file stands in the state member's own room and names the save point it follows**,
by that save point's SHA, or none where the run began with no save point. Its name is
`changes-<n>`, `n` one more than the highest that stands. It is begun as the run's
member stands, and a run that ends without a finished turn removes it, so a run that
changes nothing leaves none. It is made under another name and
then given its own, so no file ever stands with half a header. Each change in it has its
length and a checksum. **A mark at its head says how far the drive has confirmed the
file**, written after each sync. A change past the mark that is short or fails its
checksum is a torn end: the drive never confirmed it, and it is dropped with all that
follows it. One before the mark is damage, and stops the load. **A save point taken
while the agent runs starts a new file**, which follows that one and holds the changes
landed after it, those between its taking and its acknowledgement included. The older
file is removed once the new save point is read back and compared.

**At unload** the whole state is saved as a save point as section 3 states, and the save
point is read back from the drive. Its SHA must equal the one in memory. A difference
stops the unload, and it says so in plain words. The changes file is removed only after
the two are equal. **A member that ends first writes what waits**, for at most 20
seconds, so a worker that dies alone loses nothing. It then removes a file that holds no
finished turn, since no load would land any of it.

**At a load after a crash** the newest save point is loaded. Then the changes file is
landed again if it follows that save point, by the same code that landed each change the
first time. It stops at the last finished turn: changes after the last `turn.closed` are
not landed, so the model is never handed half a turn. The half turn stays on the trace.
**The file is then cut at that place, and the run goes on adding to it**, so a second
crash lands no half turn either. What the operator's rules and the appends answered in
the ended run is on its record, so none of it is held for the new one.

**An agent that elects a tool of shell-con's, or whose save point names a list of files,
has no changes landed**, at any load: admin asks for none, since its files go back to
the save point and its state goes with them (`weaver-admin-Spec` section 4). **A run
that has files keeps no changes file either**: one left by a crash before the first list
was saved would land once the tools were taken away, turns beside files that are gone.

**A turn answered within some milliseconds of the crash can be lost, and it is lost
whole**, since no answer waits for the drive. Measured on 2026-12-29 on a virtual
machine's virtual disk, every process of the agent killed at once: 10 ms after the answer
and later, each turn came back; at 5 ms and less, some did not. A power cut is not tested.

**Only the newest file is ever landed.** A save point that the operator names is loaded
without it, and so is one that the file does not follow: a new file is begun, and the
old one stands beside it until the next save point is read back and compared. The turns
in the old one were given up when the operator named the save point, so they never come
back. There is no other machinery for crashes. **`turn.closed` crosses the tee under
every election**, as its envelope at least, so that the end of a turn is always there to
stop at (`weaver-trace-Spec` section 11).

**A damaged file, or a change that fails to land again, stops the load**, in plain
words, since a load never starts on less without saying so. The operator names a save
point to go on without the file.

**What a load landed is on the record**, in `changes` on the `load` event
(`weaver-trace-Spec` section 3). `run` and `sequence` are the last landed change's, and
`count` is of the whole file: after two crashes in a row the file holds the changes of
two runs. The changes were landed over the save point that the event's `lineage` names,
and over an empty store where there is no `lineage`, and `changes` stands there too. A
run that crashed has no save point, and its finished turns live on in the state of the
next run: this event is what tells it.

**A forced unload that took no save point counts as a crash**, on the planning seat's
answer of 2026-12-29: the writer empties what it can within the unload's time, the file
stands, and the next load lands it. An operator who wants to lose the last turns names a
save point at that load.

**A drive that stops or is slow** does not stop the agent. Admin's `show` says how far
behind the drive is, as the bytes that wait and the age of the oldest, from the
member's answer to the `behind` ask (section 4). Past 64 MB
waiting, the writer stops for that run and says so, since a file with a hole is worth
nothing. It stops the same way where a landing fails, since what follows stands over a
gap. What the file holds by then is whole, and the next save point begins a new one.

**A save point that is never acknowledged is given up at a bound.** What lands after its
taking is held in memory for the next file. Past 64 MB of that, the member discards the
save point's part and says so, and this run's file goes on, which holds every change.

**An install writes no changes file.** A `Seeding` run ends in a save point of its own.
It loads what stands before it as every load does, a crash's file included, and removes
that file once its own save point is read back and compared. A diagnostic run neither
reads a changes file nor writes one.

**The SHA is compared on the saved whole**, never on a store built up again from the
changes file. SQLite's own counters in the file's head differ there, while every row is
the same.

| State | The changes file |
|---|---|
| F0, none | no changes file stands |
| F1, writing | it follows a save point, and the writer adds to it |
| F2, stopped | the writer has stopped for this run, and the file stands short |
| F3, left | the run ended without a save point of its own, and the file stands for the next load |

| From | Event | To, and what happens |
|---|---|---|
| F0 | a run stands that keeps its changes | F1, on a new file, before `restored` is answered |
| F1 | the drive stops or is slow | F1: the agent goes on, `show` says how far behind |
| F1 | more than 64 MB waits | F2: the writer says so |
| F1, F2 | unload, and the save point read back has the SHA in memory | F0: the file is removed |
| F1, F2 | unload, and the two differ | unchanged: the unload stops and says so |
| F1, F2 | a crash, or a forced unload that took no save point | F3 |
| F1 | a save point while the agent runs | F1, on a new file that follows it |
| F1 | a save point taken and not acknowledged within 64 MB of changes | F1, on the same file: the save point is given up |
| F3 | a load of the newest save point, which the file follows | F1: landed up to the last `turn.closed`, cut there, and added to |
| F3 | a load of a save point the file does not follow, or of an older one the operator names | F1, on a new file: none of the old one is landed, and it stands beside the new one until the next save point is read back and compared |
| F3 | a load that cannot read the file or land a change of it | F3: the load is refused |

The invariants, in every state:

- Nothing in the agent waits for the writer. The answer of `restored` waits for the
  making of the run's first file, and one change for that of each later one.
- The drive is never read during a turn.
- The file holds changes in the order they landed, with no hole, and never the whole
  state.
- The file is removed only after a save point has been read back and compared.
- A load lands the file only over the save point that the file names, and only up to
  the last finished turn.

The instruments are the tests of `changes.rs`, `changes/keeping.rs` and
`tests/changes.rs` in this crate, each perturbation named beside its test. The contents
of the agent's files are a later act's.

**Specified, not yet built:** the files of an agent with tools that write files are
written behind each turn, as its state is (`weaver-shell-con-amendment` SHC-10).

### 3.2 An earlier run's lines, from the coordinator

On the operator's rulings of 2026-12-30 on playing on
(`weaver-admin-operator-contract` section 8.21.1). A load that plays on holds the state
of an earlier run as it was at a cut. The save point that the run opened on is restored
as at every load. The run's lines after it, up to the cut, then come from the
coordinator, announced by `landing` (`weaver-coordinator-state-contract` section 2). The
trace holds them, as the changes file held them.

- **They land by the code that landed them the first time**, and what the operator's
  rules and the appends answered then is not held again.
- **A line that the schema refuses is passed over and not counted**, since it landed
  nowhere the first time either. The changes file never holds such a line, and a trace
  does. A part of a declared table is the exception, as in section 4.
- **Anything else that does not land refuses the load**, by `restored`, and no save
  point is taken.
- They are refused where no save point stands, where the load lands or keeps a changes
  file, and where anything landed before them.

The member writes none of them to the drive. Its instruments are the tests of
`tests/changes.rs`.

### 3.3 The second set, for a fork

On the operator's approval of 2026-12-31 (`weaver-admin-operator-contract` section
8.23). While a side run stands, the member holds two sets of tables. The first is the
agent's own, and nothing touches it. The second is the side run's, in memory alone.

**How it is made.** It begins as the save point whose descriptor the ask brings, judged
as at a load. An ask that brings none is refused. Over it land, by the
code of section 3.1 and 3.2, one of two:

- **the member's own changes file**, up to the last change of the cut's turn. What
  still waits for the drive is written first, and then the file is read and nothing is
  added for this. It must follow that save point, must not have stopped, and must hold
  the end of that turn;
- or **the lines that the coordinator sends**, as in section 3.2.

**It is made whole or not at all.** A failure drops it, answers the ask with the reason,
and changes nothing of the first set or its file.

**Both sets stand on one laid schema.** What the schema forbids for the first set it
forbids for the second, a table's `access` among it: a write to a table marked `read` is
refused in a fork as in the real run.

**One switch decides where a line goes.** From the answer to `fork` until `end_fork`,
every line and every ask is the second set's. **The line's own run is held against it**:
a line that does not name the side run then, or that names it at any other time, lands
nowhere and is said on standard error. It is a fault of the agent's own and never the
person's. **A set that misses a line of its own run takes no save point after it**:
`snapshot` is refused, and that refusal stands on the trace as any. No kind of line says
the loss itself: `state_lost` claims that no event from the lost one on is in state,
which is not so here.
The rules' outcomes and the appends' are held apart for each set.

**The second set is never written to the drive.** It joins no changes file, `snapshot`
over it is refused, and `end_fork` drops it. The member's end drops it too.

**Memory.** For a moment the member holds the first set and up to three copies of the
save point. Admin judges the room for it before (`weaver-admin-Spec` section 4.3).

## 4. The ingest and the serve

The seam's traffic is the contract's `election` opener, its `distillate`
stream, and since 2026-08-19 its `ask` and `answer`, and this crate's half
is mechanical: parse, insert, index nothing per event, answer exactly what
was asked. **A distillate lands whole or not at all**: the
parse completes before any write, and the event row with its field and typed rows go
in as one transaction that rolls back entire on any failure, because a
distillate held in part would be an attributable envelope over missing
pairs, a corruption custody cannot detect later. A distillate that does not
parse is dropped whole, per the contract's malformed-row clause, and the
defect waits for the serve direction to give its surfacing a voice. Inserts
ride the sequence order the coordinator loop owes, and a gap in sequence is not this
crate's to notice: the record is the account
of what happened, and custody keeps what arrives.

```graph
node: state-distillate-lands-whole
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-distillate-lands-whole
```

**The serve half, shaped by its first asker per the charter's cell.** An
`ask` frame arriving on the stream is handled in stream order by the same
loop that lands distillates, which is what delivers the contract's
answered-against clause without a lock or an isolation level: the holdings at the
ask's position are the holdings, because nothing lands between reading the
ask and answering it.

**Every standing serve query restricts to the opener's session, and the restriction is
the query's rather than the caller's.** The contract's `election` carries the session
the load declared, per its 2026-08-20 amendment, and this crate holds it for the
channel's life and puts it in the `WHERE` of every read below. It is stated here as a
shape rather than left to a reader because the defect it repairs was invisible: both
queries once read the whole table, answering across every session a store file had ever
held, and the answers looked perfectly well formed - a shape ask reporting a lifetime's
runs as this session's, and a recall reaching a fact the operator believed a session cut
had retired. Nothing surfaced it until a fresh session reported twenty-eight earlier
runs it never had. **A store holding more than one session is the normal case rather
than the broken one**, and since the operator's ruling of 2026-10-02 it is the design:
state carries across sessions under custody, per `weaver-state-PRD` section 3, and the
store holds one database for the agent with no boundary of its own between its sessions.
**So the restriction is each standing ask's definition and not a wall of the store's**:
the asks that read held events, `shape`, `recall`, `replay`, `identity` and `read`, each
answer within the declared session because that is what each was elected to answer, and
a further ask may reach across sessions where its definition says so. The `query` ask
is one: it reads the declared tables, which carry no session, and the store's `turn`,
`event`, `message` and `part` across every session (below).
Which sessions an answer reaches is a loop opinion like the typed tables of section 3,
and it moves with them.

```graph
node: state-serve-restricts-to-the-session
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-serve-restricts-to-the-session
```

The `shape` ask runs one grouped count over the event table, and the landing order the
contract's first-seen clause asks for is the `id` column's, custody's own order key: the
run groups are ordered by the least `id` each holds, each carrying its kinds and their
counts as the envelope spelled them, rendered as the contract's answer frame and written
back on the channel as one answer frame, the frame's byte shape riding the encoding
election of section 6. The `recall` ask reads the event rows of the four message kinds
and of `message.restored`, which records written before 2026-10-02 carry, with their
pairs, ordered by the `id` column like every landing-order answer, and where
`last-turns` bounds it the bound resolves as the distinct session, run, and turn triples
of the most recent turns by id that hold a row of those kinds, the rows outside them
left unread, a turn label
recurring across runs naming two different turns. The answer serves each event as the
distillate's own shape, envelope and pairs, each pair the value that crossed: read back
from `field`, or rendered from section 3's typed rows through the renderer the landing
checked it against. One reader serves every answer, so the recall, the replay and the
identity cannot spell one event two ways. The `grants` ask reads no event row: it reads
the store's own boundary, which with the store in memory is the member's room, the
owner, group and mode of the territory's `state/`, read through the descriptor the
member holds for the room and never by path, and answers them in a fixed order as
`{"answer":{"grants":{"surface":[...]}}}`, each line a string, per the contract's fourth
ask of 2026-09-04. The `identity` ask reads the event rows of kind `message.system`
whose turn is absent and whose run is the run of the newest such row, ordered by the
`id` column, with their pairs, and answers them as
`{"answer":{"identity":{"messages":[...]}}}`, each the distillate's own shape, an empty
list where the session holds none, per the contract's fifth ask of 2026-09-04. The
`read` ask reads the event rows of kind `state.write` in the declared session whose pair
keyed `key` holds the asked key's canonical JSON, takes the one of greatest `id`, and
answers `{"answer":{"read":{"found":true,"value":V,"written":{"run":R,"sequence":N,"landed":L}}}}`,
`V` that row's `value` pair spliced as it crossed through the one reader every answer
uses, and `R`, `N` and `L` that row's `run`, `sequence` and `id` (section 3), or
`{"answer":{"read":{"found":false}}}` where there is none, per the contract's eighth ask
of 2026-12-03. **An install's turnless `state.write` lands and reads as any other**
(`weaver-trace-Spec` section 3, on the operator's ruling of 2026-12-10): the rule names no
turn, so a loop's `read` of a keyed entry, one whose key names no declared table,
answers the installed value at a later load until a write of the key is newer, and a
bounded recall, which carries no turnless row, never carries it. **No table is added
for the write**: a write lands as an event row and its two pairs like any distillate,
the tee carrying both pairs whatever the election, and a save point's image holds it
with every other row, so a restored load reads it back. **Install
state's rows land in their table**, on the operator's rulings of 2026-12-11 that Install
state sends each table as one entry and of 2026-12-14 that a table too large for one
crosses as parts: a turnless `state.write`, which only a `Seeding` run authors
(`weaver-trace-Spec` section 5), whose key names a declared table of the laid schema,
or one of its parts, carries that table's rows as its value, an array of objects, or
for a split table's first part an object of exactly `parts`, its count, and `rows`,
that array (the operator's pick of 2026-12-15), and the member
inserts each object as a row of that table in the same transaction as the write's
`event` and `field` rows. A row the table refuses, one whose members are not exactly the
table's columns, whose value is not of its column's type (an `integer` column's from
-2^63 to 2^63 - 1, the engine's range, narrower than the write grammar's), whose key the
table already holds, or whose `required` column is absent or null, rolls the whole
landing back, the table refusing by its own `STRICT` typing and checks where the member
would bind a value its column cannot hold (section 3), so
the run's `read` of the key does not find the write and the install refuses
(`weaver-coordinator-Spec` section 6.1). **A part lands after the parts before it**: its
key is the table's name, a `.` and its number from `2`, in decimal with no leading zero,
and its rows join the rows the earlier parts landed, so a key an earlier part landed is
one the table already holds and rolls the part's landing back. A later part that states
a count, or a counted part's object of any other members, is not rows and is refused.
Admin judges the parts' order, their count and their keys before any lock (`weaver-admin-Spec` section 4), and the member
lands a part's key only where the table is declared and the part is of that shape. The
install is whole or not at all, a refused part refusing the run, which publishes no save
point: the parts before it stand, each landed in its own transaction, and the member
answers no later `snapshot` (section 3). **An install in a series lands the same
way**, on the operator's approval of 2026-12-24 (`weaver-admin-Spec` section 4.1): at
most 8192 writes in one `Seeding` run, each in its own transaction, a table crossing
in as many parts as the series holds. The member tells no frame from another and
holds no bound on the count. **A part is then held twice**, as written in its write's
`field` row, which the run's `read` answers, and as its rows in the table, so a
library's table costs the store about twice its text before any index, and a save
point's image holds both (`weaver-admin-Spec` section 4.1, the planning figures).
**A part reaches a search index through its table's rows alone.** Over a table that
carries a search index kept by triggers, a part lands by the same plain `INSERT` of each
row, so the insert trigger writes the row's terms inside the part's own transaction, and
a refused part rolls back its rows and their terms whole. A series deletes and updates
no row: its run restores no save point, so a table installed again lands whole in an
empty store, its index with it, and a key an earlier part landed refuses the part. A
later act that removes or replaces a row in place does it by the plain `DELETE` or
`UPDATE`, which the triggers follow in the same transaction. An install that ever stages
its rows otherwise, past the triggers, names the index's rebuild before its save point
is taken. **A
row of a declared table is not found by
`read`**, which answers from `event` and `field` by the write's key.
**An installed table answers no `read` in a later load**, whatever its `access`: a
turnless write whose key is a declared table's name or a part's, among the holdings a
save point brought, is passed over, so a query is the one way to a table's rows. The
member holds the newest event's `id` at the adoption and judges by it, so the run that
lands such a write reads it back, its rows whole, which is how the install proves it. A
loop's own `write` under such a key carries its turn and answers as any other does. A
row's own key names no write. A loop finds a row by the named query ask (`weaver-coordinator-loop-contract`
section 2.2, below). So an existing agent recreated under template 1 has its entries
installed as keyed entries, keys that name no table, which `read` finds as before, and
they are rows of `entries`, found by the template's named query, only where the
operator or Weaver Web installs them so (`weaver-types-Spec` section 2.1). An existing
entry whose key is a declared table's name, `entries` under template 1, is judged as that
table's rows, and admin refuses it `PromptRefused` naming `entries`, before any lock,
where it is not those rows (`weaver-admin-Spec` section 4), a write of it that reached
the member landing in the table or rolling back. So an agent holding such an entry is
not carried under template 1, since a loop that reads that key by `read` would lose it.
Moving such an agent (another key for the entry, another template, or a loop changed to
find the rows by a named query) is the operator's and Weaver Web's, and admin converts
nothing. A turnless write whose key names no table lands as
before, and a loop's `write`, which always carries a turn, never lands in a declared
table, a cut the operator approved on 2026-12-11. An action row's append is apart from
it (section 3).

**The `query` ask runs a named query, the laid schema's or a row's** (section 3), per
the contract's ninth ask of 2026-12-12 (`weaver-coordinator-state-contract` section 2). The
member finds the query the laid schema declares under the ask's `name`, or the proven
row of `queries` of that name, and answers
`{"answer":{"query":{"refused":"unknown-query"}}}` where none is. **A row's answer holds
at most its `most_rows`**, and `more` is true where one more stood. **Where the row holds
a `frame`, the answer closes with it**, a `frame` member after `more`, counted inside
the answer's bound. A refusal carries none. It answers the refusal `parameters` where
`params` does not hold exactly the query's declared parameters, each once by name, or
where a value is not of its declared type: a `text` parameter a string, an `integer` one
an integer from -2^63 to 2^63 - 1, and a `boolean` one `true` or `false`, bound as 1 or
0 as a `boolean` column holds it (section 3). **It runs the statement section 3 proved
at open**, prepared on the live connection from the same text under the same authorizer,
and **binds each parameter by name** to the `:name` the statement references, never
splicing a value into the statement's text. It maps each result value by the engine's
type: a null as `null`, an integer as a JSON integer, a text in a result column the
proof marked a `json` column's (section 3) as that value, spliced raw as its stored
compact spelling where it parses as a written value (`weaver-coordinator-loop-contract`
section 2.2) whose text is its own compact spelling, and every other text as a JSON
string, so a `boolean` column answers 0 or 1 and an expression over a `json` column a
string. A real number, a blob, a text that is not valid UTF-8, or a marked column's
value that is not a written value in its own compact spelling (a compound `SELECT`'s
later arm, section 3) refuses the answer `value-type`, since no frame of the seam
carries one. It holds no write: the proof found the statement read-only and the
authorizer holds it to a `SELECT` of the declared tables. **Declared tables carry no
session**, so the query reads them whole, and the session restriction of the standing
asks above is not its definition. Row order is the statement's, the engine's own where
it names no `ORDER BY`.

**The answer is bounded at `QUERY_ANSWER_BOUND`, 65280 bytes of its value's spelling**
(`weaver-coordinator-loop-contract` section 2.2). The member renders
`{"columns":[...],"rows":[...],"more":B}` compactly, in the spelling of a written value,
`columns` the statement's result column names in order. **The column names count inside
the bound**: where `{"columns":[...],"rows":[],"more":false}` would pass it, the member
steps the statement not at all and answers `{"answer":{"query":{"refused":"bound"}}}`.
**Otherwise it adds a row only where the value spelled with `"more":false` stays inside
the bound**, as the statement steps, so a statement that ends there answers `more` false
inside the bound. It stops at the first row that would pass it, stepping the statement
no further, and answers `more` true, a spelling one byte shorter. A first row past the
bound answers `rows` empty and `more` true. A statement stepped to its end answers
`more` false. A value that refuses `value-type` refuses only where the member reached
it, in a row it rendered or was rendering, so a row after the stop is never judged. The
answer frame is `{"answer":{"query":V}}`, or `{"answer":{"query":V,"origin":O}}` for a
query that reads a table taking appends or rules, at most 65,322 octets with its
newline, or `{"answer":{"query":{"refused":R}}}`. **`O` is the answer's mark**
(`state-management-spec-15` VB-APPEND and section 3): the least trusted origin any row
of the tables taking appends or rules that the query reads has held since the member
opened, in the order `external`, `filter`, `tool`, `model`, `loop`, `runtime`,
`operator`, a text none of them spells read as `external`. Every row of a rule's table
is `filter` (`state-management-spec-16` TF-ROW), so a query that reads one that has held
a row is marked `filter` or less trusted. The member reads each such table's least
trusted `origin` at open, from the rows the restore stood, and lowers it as it lands a
row, and never raises it, so the mark is never more trusted than a row the query could
have read. Where none of those tables has held a row, the answer carries no `origin`,
since it holds none of their text. **A query that reads `part` is marked `external`**
whatever else it reads, since a `part` row holds the text of a message, the world's
included, and the store keeps no origin on it. The proof records the read as it records
a read of a table taking appends.

**The time bound is `QUERY_TIME_BOUND`**, 500 milliseconds, a constant of this crate,
counted from the moment the member reads the ask's frame, the statement's preparation
included. The member reads the monotonic clock as it reads the frame and registers the
engine's progress handler (`sqlite3_progress_handler`) for the query's run alone, called
every 1000 virtual-machine steps, and removes it after, so no other ask's statement
meets it. The handler returns non-zero once the bound has passed since that read, which
interrupts the statement with `SQLITE_INTERRUPT`, and the member resets the statement
and answers `{"answer":{"query":{"refused":"interrupted"}}}`. So a recursive query that
does not end never holds the member, and the next ask is answered in its turn. **The
bound is a time and not a step count**, because a step is not a time. What it does not
cover, the distillates landed ahead of the ask, the steps between two of the handler's
calls that run past it, and a late answer, is stated in `weaver-coordinator-loop-contract` section 2.2. The answer a given
store gives may therefore differ between machines at the bound, and the record holds
what was answered. **One function call is one step**, so the handler cannot interrupt
a call that grows a value: for the run alone, beside the handler, the member holds
`SQLITE_LIMIT_LENGTH` at `QUERY_LENGTH_BOUND`, 1 MiB, far past any value an answer
carries, and restores the connection's own limit after, since a landing carries values
past it. A call growing a string or a blob past it fails at once.

**An error the engine raises while the query runs answers `engine`**, on the planning
seat's ruling of 2026-12-17 (found in review): a text given to `json()` that is not
JSON, an integer overflow such as `abs()` of -2^63, a value past the length limit, a
statement refused at its prepare. The member answers
`{"answer":{"query":{"refused":"engine"}}}` and stands, and the next ask is answered,
so a loop's parameter never retires the state seam. The handler's interruption answers
`interrupted`, and a store that failed (the engine's codes for a full, corrupt,
unreadable or busy store, or one out of memory) answers nothing, as any ask's
failure does. **Every answer is one line**, ended by its line feed, since the
coordinator loop reads the seam by lines.

**A query's run admits what the FTS5 module itself asks, where the laid schema
declares a search index** (section 3). The module prepares its own statements on the
query's connection, each the first time it needs it: as the statement steps, or as it
prepares on a connection that adopted an image. The authorizer judges them as it
judges the query's. Measured on the member's engine, SQLite 3.50.2, over an index of
40,000 rows, they are a `SELECT`, reads of the index and of its table, reads of
`<name>_config`, `<name>_idx` and `<name>_docsize`, and `PRAGMA data_version`, by which
the module learns whether the store changed under the records it caches. It reads
`<name>_data` through the engine's blob interface, which no authorizer judges. So for
the run alone the member widens the proof's authorizer by two things and no more:
`SQLITE_READ` of each declared index's four shadow tables, and `SQLITE_PRAGMA` of
`data_version` with no value, its read form. Every other pragma stays denied,
`data_version` given a value among them. The run prepares only a statement the proof
passed, which holds no pragma and names no shadow table, so the widening reaches the
module's statements and never the file's. **The `MATCH` expression is a parameter's
text**, bound as every parameter is and never part of the statement's text. The module
reads it as its own query language, terms, phrases, prefixes, column filters, `NEAR`,
`AND`, `OR` and `NOT`, over that one index, so it reaches no other table. An
expression the module cannot read is an error the engine raises while the query runs
and answers `engine` (above), and the member stands. `snippet` and `highlight` answer
text, a string in the answer, and the answer's bound cuts a search's rows as it cuts
any (above). `rank` and `bm25` are real numbers, so a query orders by them, and one
that selects them refuses `value-type`. The time bound holds a search as it holds any
statement: the handler is called as the module's own statements step too. Measured on
the member's engine in a test build, over 88 MiB of searched text, the costliest of
the five expressions tried, a phrase of two common words that are never adjacent, ran
133 ms whole, and asked with its bound already passed it answered `interrupted` within
10 ms. A search over the 262,144 bytes one install carries ends within 3 ms, before the
handler's first call. **An expression can cost more than the bound on an idle machine.**
A prefix gathers every term under it, and `OR`, `AND` and `NEAR` add the cost of their
parts. Measured in a release build over 100,000 made rows, 32.5 MB of searched text,
under a query that ranks its hits and keeps the best 20,000, the 26 one-letter prefixes
joined by `OR` take 1.7 s of processor time where nothing bounds them, and that
expression joined to itself sixteen times by `AND` takes 39 s. Eight one-letter prefixes
joined by `AND` or under `NEAR` take 0.3 to 0.7 s, there and over a documentation table
of 85,475 rows, so the same search can answer on one machine and not on another. Under
the bound each expression that passed it was interrupted, after at most 540 ms of
processor time. So a caller that takes its expression from a model's text, or from any
text it did not write, must be able to meet `interrupted` on an idle machine: the
refusal alone, with no row and no part of an answer, after which the next ask is
answered. A narrower expression is the caller's to send. **The bound is the clock's and
not the processor's**, so a member the machine starves may answer `interrupted` to a
search that is cheap. **A searched table's rows are Install state's**
(`weaver-types-Spec` section 2.1), so a query that reads its index answers no mark.

**A `state.append` distillate runs what it names in the same transaction as its event
row**, the named append or the prepared write that adds, per the contract's `append` ask
(`weaver-coordinator-state-contract` section 2). The tee carries every `state.append` whole
whatever the election (`weaver-trace-Spec` section 11). The member finds the append or
the write the record names, binds each column's parameter from the record's `values` by
the column's name, and runs the statement section 3 proved. The event row, its field
rows and the appended row commit together, or the landing rolls back whole and nothing
of it stands. **The member holds the outcome by the record's `run` and `sequence`**:
`landed`, or `refused` with its reason, `landing-refused` where the table refused the
row (a type, a constraint, a key it already holds), where the record's `table` is not
the append's, or where its `values` is not one object holding a value of the column's
type, or `null` where it may be empty, for the columns the append binds, each member
named once, and no other member, and `unknown-append` where the laid schema declares no
append of that name and no write that adds. A store that fails under the landing records
no outcome, so the ask answers `no-record`. **It drops an outcome when the `append` ask
reads it.** The coordinator loop asks each append's outcome before it authors its next
`state.append` (`weaver-coordinator-state-contract` section 2), so at most one outcome
stands unread, and every `state.append` the member records an outcome for, landed or
refused, drops the one that stands, since no ask can still reach it. The holding is one
outcome under every election. A `state.change` and a `state.remove` share it.

**A `state.change` and a `state.remove` distillate run their prepared write the same
way**, in one transaction with the event row, on the operator's approval of 2026-12-28.
The member finds the write by the record's `write`, and refuses where it does not do
what the kind says or its table is not the record's. It reads the row the record's
`values` name and compares it with the record's `before`, member by member. **Where the
row is gone, or is not the one `before` holds, nothing is changed** and the outcome is
`landing-refused`, as it is where the statement reaches other than one row or the table
refuses it. The outcome is held and read as an append's is.

**The `prepare` ask says what a change would do, before any record of it stands**:
`{"ask":"prepare","name":N,"values":{...}}`. It changes nothing. It answers

```json
{"answer":{"prepare":{"does":D,"table":T,"fills":{"<column>":"turn"|"time"|"origin"},"before":{...}}}}
{"answer":{"prepare":{"refused":R}}}
```

`does` is `add`, `change` or `remove`, `fills` names the columns the coordinator loop
fills and from what, and `before` is the whole old row, absent for an add. **The old row
is spelled as an object of every column in the table's order**: an empty one `null`, a
`boolean` `true` or `false`, and a `json` column's text as a string. `R` is the first of
these that holds:

| `R` | When |
| --- | --- |
| `unknown-write` | the schema declares no append and no write of that name |
| `values` | a column is not one the change takes, is named twice, or has a value of another type; a required column or one of the key is `null`; a change or a remove leaves a column out, or an add leaves out a required one |
| `row-stands` | an add's key is there |
| `no-row` | a change's or a remove's row is not there |
| `values` | the old row's spelling is past 61440 bytes, so no record could hold it |

An add whose key the store assigns meets neither of the row refusals. The ask is
answered against the holdings the stream carried before it, immediately, parking never.

**A number the store gave a row is not given again**, so a note's number names one note
for good. For each table whose key the store assigns, the member holds the highest
number a `state.remove` took out. It reads them at the open from the `state.remove` rows
the save point holds, and raises one as a remove lands. A new row takes the number after
it where no higher row stands, and otherwise the engine's next. **What this does not
cover**: after a stop that took no save point, the remove and the number are lost
together, with every other change since the last save.

Section 3.1's changes file narrows that loss to the changes it does not land.

**Every distillate runs the laid schema's rules after its event row lands**, in the
same transaction (`state-management-spec-16` TF-RUN): each rule whose `kind` is the
line's kind and whose conditions hold on the line's pairs and carried pairs, in the
file's order. **A frame's `carried` pairs land as no field row**: the tee carries them
for the rules apart from the operator's election (`weaver-trace-Spec` section 11), the
member reads them for the rules and drops them, so `field` holds what the operator
elected and recall serves no other member. **The event row lands for every line that
crosses**, with the envelope's members, one that crossed only because a rule names its
kind included: that line leaves its event row and no field row
(`state-management-spec-16` section 3). The member binds each copied column
from the pairs, the carried pairs or the envelope by the rule's path, under
`state-management-spec-16` section 3's table of types, and the three filled columns
from the envelope's `run` and `sequence` and the mark `filter`. It inserts each rule's
row inside its own nested save point of the landing, so a rule whose row is refused
rolls back alone: the event row, its field rows and every other rule's row stand, and a
refusal is no fault. A refusal is `type-mismatch`, `missing-member`, `row-too-large`
past 61440 bytes of copied values or for a member the tee left out for size, one the
frame names in `elided`, or one absent from a frame longer than
`CARRYING_ELECTED_BOUND`, 196,608 bytes with its newline, in which the tee adds and
names nothing (`weaver-trace-Spec` section 11),
`tables-full` past `RULE_TABLES_BOUND` (section 3), or `landing-refused` where the
table refused the row. **A row refused for more than one reason names the first met**:
the first copy, in the rule's order, whose member refuses it, then the row's bound, then
the tables' bound, then the table's own refusal. A store that fails under the landing is
the landing's failure, as for any distillate, and records no outcome.

**The member holds each matched rule's outcome until an ask acknowledges it**
(`state-management-spec-16` TF-RECORD). It numbers a run's outcomes from 1, in landing
order, and holds `{"n":N,"sequence":S,"rule":R,"row":K}` where the row landed with key
`K`, or `{"n":N,"sequence":S,"rule":R,"refused":C}`. It holds at most 1024 outcomes not
yet acknowledged (`FILTER_OUTCOME_BOUND`), a bound on what is held between asks and not
per run. Past it, it holds a gap instead, `{"from_n":N1,"through_n":N2,
"from_sequence":S1,"through_sequence":S2,"landed":L,"refused":F}`, naming the outcomes
it did not hold, which are contiguous, since the holding stays full until an ask
acknowledges it. **A gap an answer has named does not grow**, so no outcome is recorded
twice: the outcomes past the bound after that answer open the next gap, which stands
alone once an ask acknowledges the first. Where the next ask does not acknowledge the
first, its answer was never recorded, and that ask joins the two gaps and the outcomes
held between them into one, so one gap still names one contiguous run. It keeps
`through`, the highest sequence it has landed in the run.

**The `filtered` ask answers the rules' outcomes**:
`{"ask":"filtered","run":R,"ordinal":K,"acknowledged":A}`. The member drops every
outcome numbered `A` or lower, and the gap whose `through_n` is `A` or lower, then
answers `{"answer":{"filtered":{"ordinal":K,"through":S,"outcomes":[...],"gap":{...}}}}`
with every outcome it still holds, in number order, and the gap where one stands
(`weaver-coordinator-state-contract` section 2). An outcome leaves the member only once an
ask says the coordinator loop recorded it. It is answered against the holdings the
stream carried before it, immediately, parking never, so it covers every line the
coordinator loop recorded before it asked. `through` is absent where the member has
landed no line of the run the ask names, `outcomes` is then empty, and that ask drops
nothing.

**The `behind` ask answers how far behind the drive is** (section 3.1):
`{"ask":"behind","ordinal":K}` answers
`{"answer":{"behind":{"ordinal":K,"changes":{...}}}}`
(`weaver-coordinator-state-contract` section 2), `changes` absent where the member keeps
no changes file. It is answered immediately, parking never, and it waits on no drive.

**The `append` ask answers one append's, change's or remove's outcome**:
`{"ask":"append","run":R, "sequence":S}` answers `{"answer":{"append":"landed"}}`,
`{"answer":{"append":{"refused":"landing-refused"}}}`,
`{"answer":{"append":{"refused":"unknown-append"}}}`, or
`{"answer":{"append":{"refused":"no-record"}}}` where no outcome is held for that run
and sequence: no `state.append`, `state.change` or `state.remove` there has been
carried, or the store failed under its landing and recorded none (above), or the ask
already read it. It is answered against the holdings the stream carried before it,
immediately, parking never, so the record always precedes the ask that reads its
outcome.

**A `state.clear` distillate deletes the rows it names**, in one transaction with its
event row (`weaver-trace-Spec` section 3): every row of each table its `tables` names.
**Its `tables` must be exactly the tables of the nine the laid schema declares, in their
order**: the nine where it declares them all, `routes` alone where it declares none of
the eight, and either followed by `queries` where the schema declares it. A schema that
declares none of them has nothing to clear, so its empty
list is refused too. A record naming any other list is refused and dropped whole, as a
malformed distillate is, and the coordinator loop never authors one
(`weaver-coordinator-Spec` section 6.1). The writes the run lands after it fill the
tables again.

**The `tables` ask answers the nine tables' rows**, once per serving run, after
`restored` (`weaver-coordinator-state-contract` section 2): `{"ask":"tables"}` answers
`{"answer":{"tables":{"<table>":[<row>, ...], ...}}}`, one member for each of the nine
the laid schema declares, and `queries` last where it declares that, in the nine's
order, each row an object of its columns by name
in the table's order, **a null column left out**, its values spelled as the `query` ask
spells them (a `boolean` as 0 or 1), save a `json` column's value, spliced raw in the
spelling its frame gave it, where the `query` ask splices only a compact spelling and
refuses any other `value-type` (section 4, the `query` ask), every string in its
shortest spelling (only `"`, `\` and the control characters escaped, a control character
by its two-character escape where JSON has one), and each table's rows in its key's
order. A schema that declares none of them answers `{"answer":{"tables":{}}}`.
**The answer is bounded at `TABLES_ANSWER_BOUND`, 262144 bytes of its value's
spelling**, the bound of the one frame the nine are laid in
(`weaver-admin-operator-contract` sections 8.16 and 8.18, and for an install in a
series its first frame, section 8.20), and the member answers
`{"answer":{"tables":{"refused":"bound"}}}` where the rows pass it, which refuses the
load. **No laid set passes it.** The nine tables hold only the rows of the last frame
that laid them, Install state's, the first frame of its series or `install-tables`',
since a series holds the nine in its first frame alone (`weaver-admin-Spec` section
4.1), no append names one of them
and no loop's write lands in a declared table (section 3). Each row answers in at most
the bytes it took in that frame: a column the frame left absent or `null` is left out
here, a `boolean` is one byte here and four or five there, an integer takes its compact
spelling here and a `json` value the spelling the frame gave it, and a string its
shortest. Each table costs its name and four bytes here, against its name and twenty
bytes as an entry of the frame, and a split table's parts are one array here. So the
answer's spelling is shorter than the frame that laid it, which is at most 262144 bytes.
It holds no write and reads the declared tables whole, since they carry no session.

A malformed ask is dropped whole the way a malformed distillate is, and the resulting
silence is the coordinator loop's bound to convert into a missing answer. **The
`restored` ask answers the load's outcome**, per the contract's `restored` ask of
2026-10-02: the member judges the descriptor's save point against the opener's schema
when the opener lands, holds the outcome, and answers
`{"answer":{"restored":{"lineage":{...}}}}` with the stamp it restored, its `lineage`
carrying `digest`, `run`, `sequence` and `turn`, `{"answer":{"restored":{}}}` where it
stood empty, or `{"answer":{"restored":{"refused":"<reason>"}}}`, the reason among them
`schema-mismatch` where the save point's schema is not the opener's, `query-refused:
<name>` where a named query of the laid schema does not prove (section 3),
`append-refused: <name>` where a named append does not (section 3), `write-refused:
<name>` where a prepared write does not (section 3), `rule-refused: <name>` where a rule
does not (section 3), and `stamp disagrees with the image` where the image's own last
landing is not the stamp's, immediately and parking never. **Where the laid schema
declares `queries`, the first two of these carry a second member, `queries`** (section
3): the list of its rows in name order, each `{"name":...,"sha256":...}` with the sha256
of the text's bytes in lowercase hexadecimal, then `frame_sha256` over the `frame`'s
bytes where the row holds one, or `{"refused":"<name>"}` for the first that does not
prove. It is answered as the rows stand at the ask, so a run that wrote them asks again
and reads their proof. The answer of a schema without the table is as it was. **The
`snapshot` ask writes a save point and answers its stamp, and the finished name follows
the acknowledgement**, per the contract's sixth ask of 2026-10-02 as amended by the
operator's ruling of 2026-10-06 on #1: the ask carries `ask`, the coordinator loop's
ordinal for the exchange (Codex on #94, round 10), and the member serializes the whole
database with its schema and its stamp, writes it as a part in its room, never over one
that stands, and answers
`{"answer":{"snapshot":{"ask":N,"save-point":...,"run":...,"sequence":...,"turn":...,"digest":...}}}`
echoing the ordinal and naming the finished name the file will take, the position it
covers with the last turn that run's holdings carry, and the digest of its bytes, or
drops the ask unanswered where the write failed, the silence converting at the
coordinator loop into a missing answer like every other; on the coordinator loop's
`{"acknowledge":{"snapshot":{"ask":N,"digest":...}}}` naming that ordinal and that
digest both it links the finished name and answers
`{"answer":{"finished":{"ask":N,"save-point":...}}}`, and an acknowledgement naming no
part it holds, or one whose ordinal or digest is not the part's, or a link that fails,
is answered by nothing, the part removed. An ask without its ordinal is not this ask and
answers nothing. **The leave's save point is taken before the `unload` event**, per
`weaver-coordinator-Spec` section 6 as of A3.2, so the holdings a load restores never
carry the prior run's `unload` event, lifecycle provenance the record keeps, and a
rebuild through the preload door to the save point's stamp stops before it too, which is
what keeps the restore-equals-rebuild instrument,
`a_reloaded_store_equals_a_full_replay`, equal by construction, for every event the
door's rule carries as the tee does. **A `state.write` is the one exception until
`weaver-analysis-state-contract` draws its floor**: the tee carries it whole under every
election and the door only the paths the election names
(`weaver-coordinator-loop-contract` section 2.2), so a rebuild under an election that
does not carry both its `key` and its `value`, one naming no paths of the kind among
them, holds the write without what a read finds it by. It runs in stream order like
every ask, so the save point covers exactly the distillates the stream carried before
it, and a write that failed part way is what the load's check exists to catch.

**Six protocol bounds are this crate's elections, each named with what its
breach means, per the audit of 2026-08-26 and, for the last two, the query act of
2026-12-12.** The answer ceiling is one
mebibyte: an answer past it is not sent at all, silence the asking side's
bound converts into the missing answer per `weaver-coordinator-state-contract`
section 3, because custody never invents an answer shape for a fault. **The `replay`
answer's ceiling is its own, sixteen mebibytes** (2026-12-28), since it serves every held
event and an ordinary session reaches one mebibyte: past it the member answers the size
and the ceiling, by the same section, and says so on its standard error. The inbound frame
cap is eight mebibytes: one frame larger is not the seam's traffic and the
door that carried it ends as closure, the peer holding a credential and not
a license to exhaust this process. The answer write deadline is two
seconds: a peer that takes nothing for that long has stopped reading, and a
custodian wedged on its behalf would cost the session its custody, so the
seam retires with the holdings standing. `QUERY_ANSWER_BOUND` is 65280 bytes of a
query answer's value: a row past it is left to `more`, and column names past it refuse
`bound`, so a query answer never nears the ceiling, and the number lets the return cross
the loop seam as one message while every row Install state can land fits one answer
(`weaver-coordinator-loop-contract` section 2.2). `QUERY_TIME_BOUND` is 500 milliseconds of
a query's time in the member: a run past it is interrupted and answers `interrupted`, so
the member answers inside the coordinator loop's two seconds and a query never holds the
serve loop, save where the distillates landed ahead of the ask take the time, since the
clock starts at the member's read of the ask, or where the 1000 steps between two of the
handler's calls run past the two seconds: the coordinator loop then retires the seam as
for any late answer (`weaver-coordinator-loop-contract` section 2.2). The values are the
acts' and a measurement may move them, the meanings being the elections.

**The preload door lands its distillates through the same path the first door does, and
that is the mechanism of the contract's indistinguishability claim.** A distillate
arriving on the preload channel parses, transacts, and lands exactly as one arriving
from the tee, one code path and one store, so nothing marks how a holding arrived and
the serve restriction binds to the preload opener's session the way it binds to the
coordinator loop opener's. **The one act the preload path adds is the opener's
retirement**: receiving the preload election deletes the declared session's event, field
and typed rows in the same transaction that records the opener, before any distillate
lands, per the contract's section 2. The same transaction drops every elected index
standing and builds the preload election's, as an adoption does (section 3). An election
is the store's, not a session's, since its indexes are partial over the whole `field`
table, so after a preload the indexes standing are that election's alone, and a save
point taken under it loads under it. The path is thereby idempotent at the preload grain
- re-running it replaces the session's holdings rather than appending to them - and a
dead driver's prefix needs no cleanup act, the next opener being the cleanup. The first
door's path performs no retirement and gains no branch: the delete hangs on the preload
opener alone. **The preload opener carries no schema in this act**: the door stands
under a diagnostic binding alone, whose enter names no schema (`weaver-admin-Spec`
section 4), so the member the door stands holds no declared table and proves no named
query, and the election its landings follow is the one the preload opener declares, as
above. **It lands no `state.append`, `state.change` or `state.remove`**: with no schema
the member knows no write of the name, so each is refused as it lands and dropped whole,
its event row included, and the member says nothing of it. Bringing the schema to this
opener is a later act's, reaching WeaverAnalysis (section 3, the rebuild). **No opener
on this door lands on top of a restored save point**: every one retires the declared
session first, and what a reset left standing is the builder's to project
(`weaver-analysis-state-contract`). The lines that a play-on lands over its save point
come to a serving member through its worker, before the gate opens
(`weaver-admin-operator-contract` section 8.21.1), and never by this door. What is new
is the door's standing and its judgment, and both are conditioned facts: the member
binds the preload name only where the party that stands it names one, and that party
names it under a diagnostic binding alone, the record restore of issue
#432 retiring on the operator's rulings of 2026-10-02 on #58, holding the resolved kind
from the inventory per `weaver-admin-Spec` section 4. **That party is `weaver-admin` and
the name rides the vector**, per that Spec's section 6 as amended 2026-08-25, no
exchange this member holds carrying a path. **Section 2's choreography is closed**: the
numbers are fixed and probed, and what is settled here is that a name arrives on the
vector and not on a descriptor. The credential judgment is this member's one, the first
door authenticating by possession per the operator's ruling of 2026-08-26: the accept on
the preload name admits the operator principal and refuses every other peer before any
byte is read, the agent's among them and no longer knowable by number, the vector having
dropped the agent's uid with the first door's judgment.

**The seal is a per-standing fact, held apart from the transport, and the
replay ask reads it alone.** The member holds, for its own standing's life,
whether a preload has sealed, per that contract's section 2, and the fact
is not the preload channel's openness: it is false before any dial, false
mid-stream, false after a sealless close, and true from the seal frame on.
Where the member stands with the preload door, a `replay` ask parks until
the fact is true, surviving the preload channel's close, answered at the
seal against the sealed holdings in one frame stream like any answer. **The
`identity` ask parks on the same fact**, per the contract's section 2: a
diagnostic load asks for its prefix at the enter, before the driver has
sealed, so the ask parks where the door stands and no seal has landed and
answers at the seal against the sealed holdings, the replay ask's
replacement rule reaching the replay ask alone. Where no door stands it
answers immediately. The door's standing is the fact the member reads, and
a diagnostic load's `identity` ask answered at the seal is the record's own
prefix, which is what `weaver-analysis-Spec` section 3 says the preloaded
store answers. The parked `recall` of the record restore retires with issue
#432's restore on the operator's rulings of 2026-10-02 on #58. **The
door itself survives the channel too**: on any close of the preload
channel the member unlinks and rebinds the name and the per-channel opener
state resets, per the contract's retry mechanism, while the seal fact
stands apart and is never reset, so a retry's opener retires the dead
prefix and a parked ask still answers only at a seal. A re-stand whose bind
fails logs the fault and the member serves on doorless, the derivative
degrading rather than the standing ending, where the same failure at the
initial stand is fatal because nothing has been served yet that a death
would interrupt. The
parking is the serve
loop's and blocks nothing else: distillates land and the other asks answer
while a replay ask waits, one parked slot per channel sufficing because a
newer replay ask replaces the parked one, per the contract's retry
mechanism, the replaced ask cleared unanswered and the seal answering
whatever the slot holds when it lands. Where the member stands without the
door, the ask
answers
immediately, the query being the recall's generalized past the
message kinds: every event row of the declared session with its pairs,
ordered by the `id` column, served as the distillate's own shape.

```graph
node: state-replay-answers-at-the-seal
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-replay-answers-at-the-seal
```

**The preload name's mode is this member's election.**
`UnixListener::bind` sets none, so the name would land at `0777 & ~umask` and
the door's permissions would be whatever umask this process inherited. The
bind happens under a umask denying every bit outside the owner, so the name
lands at `0700`.

**`0700` here where the gate's door is `0770`**, per `weaver-gate-Spec`
section 3. The accept below admits `uid() == 0` and no other, so no group
reaches this door and a mode granting one would describe access it does not
offer. The credential check is the lock that decides and this is the lock that
keeps a stranger from arriving at it, which is the two-locks reasoning
`weaver-coordinator-PRD` section 5 applies to the trace descriptor.

**Elected in the creating call and not on the path afterwards**, for the
reason the gate states: a mode set after the bind leaves the name live at the
inherited mode in between, races a path an unprivileged process may be able to
swap, and on failure leaves a file behind. The umask is process-global, so the
guard serializes on it.

```graph
node: state-preload-door-states-its-mode
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-preload-door-states-its-mode
```

**`state-preload-door-stands-only-diagnostic`, below, is one half of a two-sided
claim.** This crate's half is that the member binds no name it is not given. The other
half is `weaver-admin`'s, `admin-preload-name-follows-the-kind` at `weaver-admin-Spec`
section 6, which holds the vector in **both** directions: a serving inventory carries no
name, restoring or not, and a diagnostic one carries one. **The two records do not
divide the fact evenly.** This crate's covers what the member does with what it is
given, and the vector is entirely the other side's, because a member given a name binds
it and a member given none binds none, which is this record holding rather than failing
whichever way the name was wrong. The claim is recorded twice because the two crates'
behaviours are two facts, and the seam between them is the other record's alone.

**The identifier below still names the pair's claim and this half is narrower
than its name.** `state-preload-door-stands-only-diagnostic` reads as the whole
two-sided fact, and what this record now asserts is that the member binds no
name it is not given, the kind being the other half's to hold. A rename reaches
every document that cites it and the conformance header that will cite it from
code, so it is its own act and is named here as owed rather than taken in an act
about where an assertion sits.

```graph
node: state-preload-door-stands-only-diagnostic
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-preload-door-stands-only-diagnostic

node: state-preload-door-refuses-the-agent
kind: assertion
tag: perturbation

edge: asserts
from: weaver-state
to: state-preload-door-refuses-the-agent
```

**Transformation is chartered and the shape aggregate is its first
member.** The grouped count above is custody's derivation under the
charter's license: an organized envelope fact carrying no judgment about
what any count means to a turn. Further derivations land as further asks
name what they consume, for the reserved-slot reason: a derivation nothing
reads is a data-shaped empty joint.

## 5. What is enforced, and by which instrument

**This crate's tests stand in `#[cfg(test)]` suites under `src/` beside the units
they watch, and in the integration targets under `tests/`, `run_lock.rs` among them,
which starts the member binary as admin does**, so Document Format
section 5's review rule reaches this crate at the item where an instrument sits
rather than at a directory, which is the scope that rule states. **No claim here
is cited at a test.** Every `conforms:` line in the crate sits at a `//!` file
header but one, the line inside `stand_preload_name`, which is a function the
binary runs, so none of them is a sighting under that rule.

**Requiring a perturbation-verified test.** The claims below stand today, each watched
where the behaviour sits, the store primitive's landed on 2026-10-05 as instruments of
the `preload_door` suite beside the room's own unit tests.

- The member holds the run lock for its life, watched by the member binary started as
  admin starts it, a stream socket at 3 and a stand-in lock at 9, and read from outside
  while it serves: its descriptor table shows 9 close-on-exec and still open. The
  perturbations drop the first act, and the flag never appears, and close the inherited
  descriptor, and a load killed before its worker starts leaves a member the next load
  cannot find.

- The standing asks restrict to the opener's session, watched by dropping the
  `WHERE session` predicate from any standing read, which returns an earlier
  session's runs to a shape answer and an earlier session's rows to a recall. The
  claim is now each ask's definition rather than the store's boundary, per section
  4, and it moves with the asks when an act moves them. A named query reads past it,
  watched by a laid query joining `turn` and `event` that answers two sessions' rows
  while `shape`, `recall`, `replay` and `identity` answer the running session's alone.
- The `turn` table lands, rebuilds and adopts as section 3 states, watched by a
  record of three `turn.started` events carrying `conversation` landing three rows, one
  without it landing none, a `source` that does not read refusing the distillate whole,
  the same record landed afresh and restored from a save point standing equal rows, and
  an image whose catalog lacks `turn` adopting it empty, judged against its stamp as
  taken. The perturbations land a row for every `turn.started`, skip standing the table
  in the adoption, and compare the stamp with the standing catalog alone. The proof
  admits a read of `turn`, `event`, `message` and `part` and refuses one of `field`,
  `measurement` and `series`, and a query that reads `part` is marked `external`,
  watched by leaving a table out of the admitted four, admitting every store table, and
  dropping the mark's `part` branch.
- The laid rules land as sections 3 and 4 state (`state-management-spec-16` section 10),
  each clause watched at the landing: a rule runs on its own kind and only where every
  condition holds, a value is taken by its column's type at the edges of a signed 64-bit
  integer, a refused row leaves the event row and every other rule's row standing, a
  carried pair lands as no field row, a line that crossed for a rule alone lands its
  event row, each row carries its event's run and sequence and the mark `filter`, a row
  past 61440 bytes or past `RULE_TABLES_BOUND` is refused, and a restore stands the rows
  and their sum. A rule whose statement would write another table, a trigger's among
  them, refuses the opener. The perturbations drop each judgment in turn.
- The rules' outcomes stay held until an ask acknowledges them, per section 4: 1024 are
  held and the 1025th opens the gap, an ask drops only what it acknowledges, `through`
  stays where a landing failed, and an ask is answered against the lines before it on
  the stream and none after it. The perturbations hold the 1025th, drop an outcome as it
  is answered, move `through` on a failed landing, and answer the ask ahead of a line
  carried before it.
- The `read` ask answers the newest write under its key, watched by ordering the rows
  by ascending `id`, which answers the oldest of two writes, and by dropping the key
  predicate, which answers another key's value. Its `written` names the chosen row,
  watched by answering the first row's `sequence` or `id` beside the newest row's
  value. An installed table's name and a part's answer no write after an adoption, and
  answer in the run that landed them, watched by answering the restored writes; a key in
  other letters, one that begins alike and one of no part's number answer as before.
- **A table's `access` and the prepared writes** are watched each by itself
  (`crates/weaver-state/src/engine/sqlite/laid/tests/access.rs`): the ways a statement names a table, those the engine raises no read for among them,
  over a hidden one and over a read one; the hidden table's search index
  and its shadow tables; a run held to the lock after its proof; each write's statement,
  its proof under each of the others' leave, and the one row it reaches.
- **A loop's change of a row** is watched by itself
  (`crates/weaver-state/src/engine/sqlite/laid/tests/writes.rs`): what `prepare`
  answers, each of its reasons and that it changes nothing; the old row past its bound;
  a change and a remove run only over the row `before` holds, one changed or gone since
  then left as it is with no event row; an add under a key that stands; a removed row's
  number not given again, in the run and after a save point is loaded; and the origin a
  changed row lowers a query's mark to.
- The `query` ask refuses by name, by parameters and by value type, per section 4,
  each watched under template 1 (`weaver-types-Spec` section 2.1), a row keyed `7`
  among its installed rows, with three more laid queries beside its `entry`. A name the
  schema does not declare answers `unknown-query`, perturbed by answering an unknown
  name with `columns` and `rows` empty. `params` missing the declared `key`, carrying a
  member beside it, or holding the integer 7 for it answers `parameters`, perturbed once
  by dropping the check for an undeclared member, and the query runs with the extra one
  ignored, and once by dropping the type check, and the engine's own conversion answers
  the row keyed `7`. A laid query whose result holds a real number, `SELECT 1.5`, one
  whose result holds a blob, `SELECT x'00'`, and one whose result holds text that is not
  valid UTF-8, `SELECT CAST(x'ff' AS TEXT)`, each answer `value-type`, perturbed by
  rendering a real as a JSON number, a blob as a string and the text with replacement
  characters, and each answer stands.
- The `query` answer stays inside `QUERY_ANSWER_BOUND`, per section 4. A query whose
  rows spell past 65280 bytes in total, a declared table crossed with itself among them,
  answers the rows that fit, its value's spelling at most 65280 bytes and `more` true,
  where the next row would have passed the bound, and a query whose first row spells
  past the bound, a 40,000-byte `text` column selected twice among them, answers `rows`
  empty and `more` true. A query stepped to its end answers `more` false. The
  perturbations check the bound after a row is added rather than before, and the answer
  passes 65280 bytes, and answer `more` false at the stop.
- A spliced value is judged in the spelling Install state stored, member order kept, per
  section 4: a `json` column holding `{"b":1,"a":2}`, and one holding `{"z":{"b":[1],"a":
  null}}`, each answer the stored text unchanged. The perturbation judges by parsing to a
  map that sorts members and spelling it again, and both answers refuse `value-type`.
- The fit is judged with `"more":false`, per section 4, at the exact boundary: a query
  whose rows bring the answer spelled with `false` to exactly 65280 bytes answers them
  all, `more` false, and one whose rows bring it to 65281 bytes answers all but the last
  with `more` true. The perturbation judges the fit with `"more":true`, and the second
  answers every row with `more` false, its spelling passing the bound by one byte.
- A declared table's `json` column answers its value raw, per sections 3 and 4: a laid
  query selecting a `json` column holding `{"a":[1,true]}` answers that object in the
  row, and one selecting `json_extract(<col>, '$')` over the same column answers it as a
  string. The perturbations mark no column at the proof, and the object answers as a
  string, and mark every text column, and a `text` column's value is spliced raw. A
  laid query `SELECT <json col> FROM <t> UNION ALL SELECT 'x'` answers `value-type`
  for the `'x'` row, and so do later arms of `'1.5'`, `'{"a":1,"a":2}'` and `'[ 1 ]'`.
  The perturbation judges by `json_valid` alone, and the three later arms are spliced,
  a double, a member named twice and a spelling the record would not hold.
- The time bound interrupts a query that does not end, per section 4: a laid query of a
  recursive common table expression that never ends and answers no row, `WITH RECURSIVE
  n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n WHERE i < 0`, answers
  `interrupted` within one second of the ask's send, twice the bound, and the member
  answers the next ask. The test bounds its own wait. The perturbation registers no
  progress handler, and the answer is late.
- An engine error answers `engine`, per section 4: a laid query `SELECT json(:t)`
  with `t` `{` and one `SELECT abs(:n)` with `n` -2^63 each answer `engine`, and the
  next query, and through the member the next `read`, is answered. The perturbation
  answers the engine's error as the store's fault, and the answer is silence. The
  member's full frame is a 65,322-octet line, and the coordinator loop reads it.
- The length limit holds one call, per section 4: a laid query
  `SELECT length(replace(hex(zeroblob(:n)), '00', 'ab'))` with `n` 200,000,000 answers
  `engine` inside the time bound, and the connection's own limit stands after. The
  perturbations set no limit, and the call runs past the bound, and leave it set.
- The proof refuses a function the live connection refuses, per section 3: a laid query
  `SELECT load_extension('/x')` refuses the schema. The perturbation admits every
  function at the proof, and the schema stands.
- The live authorizer holds a run to what the proof admits, per section 4: a statement
  handed to the run that never proved, reading `field`, answers `engine`. The
  perturbation allows every action in the run's authorizer, and it answers `field`'s
  rows.
- A table's search index stands with it and finds the rows Install state lands, per
  section 3: `weaver-types-Spec` section 2.1's example stands, its catalog naming the
  index, its four shadow tables and its three triggers, and its query answers the
  passage a word is in. The perturbation leaves the insert trigger out, and the query
  finds no row. A part the table refuses leaves no term, perturbed by landing the
  rows outside the landing's transaction. A deleted row is found no longer and an
  updated row is found under its new text alone, each perturbed by leaving its trigger
  out. The engine's compile options name `ENABLE_FTS5`, and a schema with an index
  whose table's key is two columns answers `schema-refused` naming the table, perturbed
  by dropping the backstop.
- The proof admits an index by name and no shadow table, per section 3: a laid query
  reading `<name>_config` refuses the schema, and so does each special command and
  `PRAGMA data_version` laid as a query. The perturbations admit the shadow tables'
  reads and the pragma at the proof, and each such schema stands.
- A run admits the module's own actions and nothing wider, per section 4: after an
  adoption, where the module prepares its statements anew, the example's query
  answers. The perturbations leave the shadow tables' reads, and then the pragma, out
  of the run's authorizer, and it answers `engine`. A statement handed to the run that
  never proved answers `engine` for `PRAGMA user_version`, for `PRAGMA data_version`
  given a value, for a read of another index's shadow table and for each special
  command, the index unchanged after. The perturbation allows every action in the
  run's authorizer, and they answer rows. The run's judgment is asked directly too:
  it admits the six reads and the one pragma, and refuses another pragma, the pragma
  given a value, another table's shadow table, and the pragma where the schema
  declares no index, each perturbed by admitting it.
- A `MATCH` expression the module cannot read answers `engine`, per section 4, and the
  next query answers: an unbalanced quote, a lone `AND`, an empty text and a column
  the index does not hold. A `MATCH` parameter holding `x' UNION SELECT title FROM docs
  --` answers `engine`, perturbed by substituting the value into the statement's text,
  and it answers every title. A search's answer is cut at the bound at the exact
  byte: rows that bring the answer to 65280 bytes answer `more` false, and one byte
  more leaves the last row out with `more` true, under the perturbations of the
  bound's own entries above. A query
  selecting `rank` answers `value-type`. A search over 5,000 rows asked with its bound
  passed answers `interrupted`, perturbed by registering no handler.
- A search index is rebuilt at an adoption, per section 3: a save point of a store
  holding a searched table's rows, adopted by a member standing the same schema,
  answers every search as the store it was taken of does and as a store that landed
  the same rows afresh does, the three catalogs equal. An image whose index was
  emptied behind its rows passes the engine's check and adopts, and the search finds
  the rows. The perturbation leaves the rebuild out of the adoption, and it finds none.
- An image in another encoding refuses at the judgment, per section 3: a UTF-16 image,
  its catalog and its rows the store's own, and an image whose header names no encoding,
  each refuse, and the live store then answers its replay, a named query and its
  identity as before and lands the next event. The perturbation leaves the judgment out,
  and the UTF-16 image is swapped in, and every ask fails.
- An index that disagrees with its table refuses the image, per section 3: an altered
  entry, one that names another row, a missing one and one too many, in an index of the
  store's, in the election's, and in those the engine makes for a key of one column and
  for a key of two, the live store standing after as in the entry above. One entry too
  many in the election's index passes the check, and the adopted index holds the rows'
  entries alone. The perturbations judge by `quick_check`, and the altered entry adopts,
  and leave the election's indexes as the image holds them, and the entry stands.
- An image whose index carries a setting refuses at the adoption, per section 3: a
  store's own image holds `version` alone in `<name>_config`, and one given a stored
  `rank`, which turns the order its searches answer in, passes the engine's check and
  its catalog agrees, and the adoption refuses it, the live holdings and their answers
  standing. Another setting, and a `version` under a key of another case or type,
  refuse too. The perturbation leaves the judgment out, and the image adopts with the
  order turned; one that folds the key's case, and one that reads it as text, each
  admit a row the module reads.
- A save point taken under another search index refuses `schema-mismatch`, per section
  3: the same rows, the index over `title` alone, and the same columns under another
  index name, each judged under its own stamp and under a stamp written to agree. The
  perturbation leaves the index's objects out of the catalog's text, and each is
  admitted.
- A broad `MATCH` expression answers `interrupted`, per section 4: over 5,000 rows the
  26 one-letter prefixes joined by `OR`, that joined to itself by `AND`, asked with a
  bound shorter than its run, and the next query answers. The perturbation registers no
  handler, and it answers its rows.
- Column names count inside the answer's bound, per section 4: a laid query `SELECT *`
  over thirty-one aliases of a declared table of 32 columns with 63-character names,
  whose 992 names spell 65,508 bytes, past 65280, answers `bound` without stepping the
  statement. The perturbation drops the check, and the answer's spelling passes 65280
  bytes with `rows` empty.
- The `query` ask binds its parameters by name and never into the statement's text,
  per section 4. A `text` parameter holding `' OR '1'='1` answers only the rows whose
  key equals that string, none under template 1's rows, perturbed by substituting each
  value into the text as a quoted literal before the prepare, and it answers every row.
  A laid query whose two parameters are declared in the order
  opposite to the statement's references answers the rows its values name, perturbed by
  binding by declared position, and the values swap.
- The indexes are built at load, watched by naming them positionally: a later
  load's differing election then falls under the earlier name through
  `CREATE INDEX IF NOT EXISTS` and one index stands where the election asks
  two. **The timing is the half no test reaches.** The build sits
  on the binary's startup path between the opener's parse and the serve loop,
  and every test that drives it calls the port directly, so what is watched is
  that the election's own indexes are built and not that they are built before
  the first distillate lands.
- The replay answers at the seal, watched by making the park ignore the seal,
  which answers the after-the-seal case from the wrong slot, and by making the
  ready check ignore it, which answers a sealless close over a prefix.
- The preload name states its mode, watched by dropping the owner-only umask
  from the bind, which leaves the name at whatever mode this process inherited.
- The member binds no name it is not given, watched where the name is decided
  rather than where it is bound: default the vector's preload positional and a
  serving load stands a door nothing should dial.
- The preload door refuses every peer but the operator, watched by dropping
  the root arm from the accept, which admits the agent's own uid.
- A distillate lands whole, watched at the embedded engine by
  `a_distillate_lands_whole_or_not_at_all`: a trigger refuses one pair inside the
  landing's transaction, and the suite requires the refusal and the holdings
  unchanged by it. The perturbation commits the event before its rows, and the
  event survives the refused landing.
- A preload landed and sealed answers like the live path, watched across the
  process boundary by the `preload_door` suite: an in-tree client writes the
  door's wire (the opener, the distillates, the seal) to one member while a tee
  feeds the same record to another, and both answer every ask as an independent
  walk of the record says, at a cut and whole, with a dead driver's prefix
  replaced by its retry and malformed openers leaving custody untouched. It runs
  inside a user namespace for the operator credential, by its watch. Perturbed by
  reading no seal (the parked asks never answer) and by an opener naming the
  source session (the reconstruction answers for the wrong session).
- A named member lands typed and serves what the record reads, watched by
  `recorded_lines_land_typed`. It distills four recorded lines through
  the tee, lands them, and requires the replay to serve every pair as it crossed,
  the served message read through the floor's type to equal the record's payload
  read the same way, and the typed tables to hold the rows. The perturbation makes
  the split type nothing: every answer still matches and the part count reads
  zero, so the test fails on the typing rather than on the bytes.
- A typed member serves only the bytes that crossed, watched by
  `what_cannot_land_typed_exactly_lands_verbatim`, which lands a spelling of each
  named member its type would change and requires it verbatim. The perturbation
  drops the render comparison from `typed::split`, and a perplexity crossing as
  `1.50` lands typed and would serve as `1.5`.
- An absent reading is absent and not zero, watched by
  `an_absent_reading_is_absent_and_not_zero` and by the null perplexity the
  recorded test lands. The perturbation defaults a measurement's missing
  perplexity to zero, and both fail.
- A string carrying U+0000 lands verbatim, watched by
  `a_nul_in_a_string_lands_verbatim` and `a_nul_in_a_message_lands_verbatim`,
  which lands a message whose text carries U+0000 and requires it served byte for
  byte from a `field` row with no part typed. The perturbation drops the holdable
  check from `typed::split`, and the embedded engine holds the part typed.
- **A reloaded store equals a full replay, and this is the store primitive's
  instrument**, per the operator's rulings of 2026-10-02 on issue #1 and #58. The
  test lands a recorded session's distillates, takes a save point part way, lands
  the rest, then stands a second store from the save point and a third from the
  record rebuilt through the save point's stamp with no save point, and requires the
  second and third to answer every ask alike and to hold the same event and field rows,
  and the same typed rows, table by table. A declared table is not compared, the
  rebuild standing none in this act (section 3). The perturbations are the stamp
  written one position late and one position early, each naming a position the holdings
  do not cover, and a rebuild that lands the record whole, ignoring the lineage the next
  run's `load` names: each must fail the equality. Across an install, the same
  instrument stands a save point from an install's turnless writes, restores it at a
  later load, and requires the rebuild to follow the lineage chain and to answer every
  key's `read` alike, `written` included. It is perturbed by a rebuild that lands what
  lies off the lineage chain of the position rebuilt, once with a run before an
  install's `load`, once with a refused install's run, and once with the record between a restored save point's position and the load that named
  it, each of which must fail the equality, and by a rebuild that ignores the lineage.
  The rebuild's schema count is watched by a record whose serving loads name two schema
  sha256s, and by one mixing a serving load that names no schema with one that names a
  schema: each must be refused whole before any opener crosses. A record whose loads
  name one schema rebuilds, and the builder says on its standard error that it rebuilt
  no declared table. The perturbation drops the count, and both refused records
  rebuild, and a count that skips a load naming no schema rebuilds the mixed one.
- A save point that fails its check is not loaded, watched at the load by one truncated
  part way and by one with a byte flipped, each handed at the spawn, each of which must
  refuse the member's start. They are admin's to refuse first, per `weaver-admin-Spec`
  section 4. The perturbation drops the check, and the flipped save point starts the
  member.
- A save point under another schema is refused on the `restored` ask, watched by a
  load handed a save point taken under a schema the store does not stand: the answer
  must name the mismatch. The perturbation answers the restored lineage regardless, and the enter
  stands on holdings the schema does not admit. The same watch hands a save point taken
  under another election and one whose `schema-file` names another file, each of which
  must answer the mismatch. The perturbations exempt the election's indexes from the
  catalog's digest and skip the `schema-file` comparison, and each save point restores.
- A named query that does not prove refuses the load, watched by three laid schemas, one
  whose query does not prepare, one whose query writes, and one whose query names a
  parameter it does not declare: each must answer `restored` with
  `query-refused: <name>`. A parameter not spelled `:name` refuses, watched by two more,
  one whose query holds an anonymous `?` and one whose query holds `@key` for its
  declared `key`, each answering `query-refused: <name>`. The perturbations strip the
  prefix before comparing the names with the declared ones, and the `@key` query
  stands, and pass over a parameter that has no name, and the `?` query stands. Two
  guards each refuse the writing query alone: the authorizer denies its write action
  (`SQLITE_INSERT`, `SQLITE_UPDATE` or
  `SQLITE_DELETE`), which is none of the actions it allows, and `sqlite3_stmt_readonly`
  reports that it writes, whatever action an authorizer admitted. So the perturbation
  lifts both, an authorizer that also allows the writing query's action with the
  readonly check dropped, and the writing query stands. Either lifted alone leaves the
  query refused by the other. The query proof admits only a `SELECT`, watched by four
  more laid schemas, each of whose query the engine reports read-only: an `ATTACH` of
  an in-memory database, a `BEGIN`, an `EXPLAIN` of a `SELECT` that proves alone, and a
  `PRAGMA` that only reads. Each must answer `query-refused: <name>`. The `ATTACH`, the
  `BEGIN` and the `PRAGMA` are each perturbed by an authorizer that also allows that
  statement's own action, `SQLITE_ATTACH`, `SQLITE_TRANSACTION` or `SQLITE_PRAGMA`, and
  that query alone stands. The `EXPLAIN` is perturbed by dropping the
  `sqlite3_stmt_isexplain` check, and it stands. The proof admits what a `SELECT` may
  hold, watched by two more laid schemas, one whose query is a recursive common table
  expression (`WITH RECURSIVE`) and one whose query reads a declared table's `json`
  column through `json_each`: each must prove, and the load stand. The perturbation is
  an authorizer that denies `SQLITE_RECURSIVE`, and the recursive query is refused,
  while the `json_each` query, which raises no `SQLITE_RECURSIVE`, still proves. The
  `json_each` query is perturbed apart by an authorizer that allows a read only of the
  declared tables, and it is refused, since the engine raises its reads as reads of a
  table named `json_each`. The read allowed by name is watched by one more laid schema,
  whose query is `SELECT name FROM pragma_table_info('event')`, and by another, apart,
  whose query is `SELECT key FROM field`, each laid schema's load answering
  `query-refused: <name>`, since a refused query refuses the opener before a second is
  proved. The perturbations are an authorizer that allows a read of any table, under
  which both stand, and one that also allows a read of the store's own tables, under
  which `SELECT key FROM field` stands while the `pragma_*` query is still refused.
- A save point is never overwritten, watched by two `snapshot` asks on unchanged
  holdings answering two names with both files standing. The perturbation writes
  to a fixed name, and the first file is lost.
- A declared table enforces its column types, watched by three landings of a turnless
  `state.write` of a declared table, each handing the landing's insert one row as the
  insert binds it, below the member's rendering of a value: one binding the text
  `seven` to an `integer` column, one binding 7 to a `boolean` column, and one binding
  malformed text to a `json` column. Each must be refused by the table, roll the landing
  back whole, the event row with it, and leave the table holding no row of it. The
  perturbation stands the table without `STRICT`, and the string lands in the `integer`
  column, and the perturbations dropping each check land the 7 and the
  malformed text.
- What the schema does not admit lands nowhere, watched today by a trigger standing in
  for a declared table's constraint in `a_distillate_lands_whole_or_not_at_all`: the
  landing rolls back whole, the event row with it, and answers `LandingRefused`, not a
  store fault. The perturbation answers every error `LandingFailed`. Install state's
  rows land with their write or not at all, watched by a turnless `state.write` of a
  declared table whose second row repeats the first's key: the table holds no row of it
  and a `read` of the key does not find the write. The perturbation inserts the rows
  outside the landing's transaction, and the first row stands.
- No save point is taken over holdings that lack what the trace holds, watched by
  `a_landing_that_fails_refuses_every_later_snapshot`: a landing that fails on a fault
  of the store leaves every later `snapshot` unanswered. The perturbations discard the
  landing's result in the drain, or drop the custody's note or the snapshot's look at
  it, and the snapshot answers.
- A schema's refusal poisons nothing, watched by
  `a_landing_the_schema_refuses_poisons_nothing`: after a landing the schema refuses,
  the next `snapshot` still answers. The perturbation holds every landing error as a
  store fault, and the snapshot answers nothing.
- A declared table's part the table refuses leaves no save point over the install in
  part, watched by `a_part_refused_at_landing_refuses_every_later_snapshot`: part 1
  lands, part 2 is refused by the table's typing, and the next `snapshot` answers
  nothing and leaves no file. The perturbations pass the refused part as an ordinary
  refusal in the drain, or answer that no distillate is a table's part, and the
  snapshot answers.
- A preload stands its own election alone, watched by
  `a_preload_under_another_election_stands_its_indexes_alone`: after the first door's
  election and a preload's retirement under another, the schema text is the one the
  preload's election stands on a fresh store. The perturbation drops the retirement's
  drop of the elected indexes, and the text holds both elections.
- A save point past the bound is never written, watched by
  `a_save_point_past_the_bound_writes_no_part` at the room and by
  `a_snapshot_past_the_bound_answers_nothing_and_leaves_no_part` at the ask: with the
  bound lowered under the file, no part stands and the ask answers nothing. The
  perturbation drops the bound check from `write_part_within`, and a part stands.
- A stamp the readers would refuse is never written, watched by
  `a_stamp_the_readers_refuse_writes_no_part` at the room and by
  `a_snapshot_over_a_run_past_the_bound_answers_nothing` at the ask. The perturbation
  drops the `stamp_bounds` call from `write_part_within`, and a part stands.
- An adopted image carries no one-gibibyte cap, watched in
  `a_distillate_lands_whole_and_survives_by_image`: the restored store's size limit
  reads unbounded. The perturbation drops the lift, and the limit reads 1073741824.

**The service engine's suites are retired with it**: the scratch PostgreSQL suites of
PR #644, the statement suite over the index naming, and the `--features postgres`
runs. **The suites that drove the `weaver-analysis` binary against the preload door are
retired too**, on the operator's ruling of 2026-10-04 that WeaverAnalysis is out of this
repository's concern: they tested that binary rather than the member, and the door they
reached is watched by the in-tree client above.

**Enforced by review, and each clause names what would buy it.** Review here
means the instrument was not bought and never that none exists, per Document
Format section 5.

- **Custody without policy** is read off the crate's surface for any door a
  judgment could enter by, a save point taken unasked among them. The claim is an
  absence spread across a surface rather than a shape, so no single compile-fail
  pin names it and a test can only watch the doors that exist. What would buy it
  is a check over the crate's exported items refusing any that ranks, judges or
  initiates, which is a shape this corpus has no instance of, and naming it is
  what keeps the claim from reading as unbuyable.
- **The store is a port** and the nearest thing to an instrument is the
  signature: the ingest and the serve take the port behind a reference and can
  name no engine, so a call reaching past it would not compile as this code
  stands. Nothing holds that signature in place, so a later act widening one of
  them to a concrete engine compiles and this claim goes quiet. What would buy
  it is a compile-fail pin over an ingest path that names an engine.
- **The member sees a descriptor and never a path into `save-points/`** is read off the
  vector and the spawn: no positional or flag names a published save point, and the
  member opens files by name only inside its own room. What would buy it is a test over
  the vector admin composes refusing any member naming `save-points/`, which is admin's
  side and its Spec's.

**The walks the seam's conformance asks for are not in this tree.** The contract's
section 8 names them and says both directions land with the acts that open the seam and
shape the surface, which have landed: the election round trip and real events to
attributable rows against the living producer, the dead-peer clause watched by killing
the member mid-run and by asking with the member gone, the replay ask observed waiting
in all three unsealed states and its retry sequence, and the answered-against clause
read in time with asks interleaved among distillates. The suites here reach most of
those properties through the port or through the unit that holds them rather than across
the seam, which is the cheaper instrument and not the one the contract names, and **the
dead-peer clause is reached by nothing here in either direction**. The save points'
custody is owed the same kind of walk, the agent's uid asked to open one in the member's
room and in the territory's `save-points/` and refused, and the member's own process
asked to write a published copy and refused. The `grants` ask reports the room's owner
and mode and asserts nothing about either, so it is a surface for that walk rather than
the walk.

**Where the records sit.** The assertion records are at the clauses that argue
the claims, across sections 1 through 4 rather than gathered here, per Document
Format section 6. The claims the store primitive adds carry no record, the
assertion record being required of nothing new until release.

## 6. Open elections

The serve surface's election closed 2026-08-19: its shape and vocabulary
landed in the contract, its query-side representation at section 4, and the
store shape's trigger fired and was answered at section 3, all elected
against the context-injection loop's real ask per the charter's cell. The
store shape was answered again 2026-09-29 with the typed landing, and the
operator's ruling of 2026-10-02 names that landing a loop opinion the store holds until
an act moves it.

- **The measurement's remaining members.** The SPU renders a generation's
  model, weights hash, token identifiers, prompt blocks, timings and residual
  reductions beside the three readings section 3 types, and `weaver-spu-Spec`
  section 6 spells none of their member names, so they land verbatim. Each types
  by section 3's rule once that section spells it and the contract's vocabulary
  names it, an act of the SPU's Spec and this seam's together rather than a name
  this crate takes from the SPU's code.
- **The transformation vocabulary, beyond its first member.** The shape
  aggregate landed with the serve act, and which further derivations
  custody performs stays elected ask by ask, because a derivation is named
  by what reads it.
- **The builder's runner.** Section 3 has the offline save-point builder rebuild
  through the preload door, which stands otherwise only under a diagnostic binding
  and is dialed by the operator's driver, so which party runs the builder before a
  serving load whose record holds events and no save point, and how such a load is
  told from an agent's first load, is an election owed with
  `weaver-analysis-state-contract` and admin's vector, neither of which this act
  moves.
- **The retirement of an agent's holdings.** A session's close no longer retires
  anything, state carrying across sessions per the charter's section 3, so what
  remains is what an operator does to retire an agent's state: the save points are
  files in the territory's `save-points/` and the member's room, and a load with no
  manifest line stands an empty store, while a manifest whose latest file is gone
  refuses the load, per `weaver-admin-Spec` section 4; a rebuild is the offline
  builder's, the trace still holding everything. A fresh state is a new agent, on the operator's ruling of
  2026-10-02 on #58.
- **The member's account name and the territory's exact key.** Deployment
  facts, elected where the spawn path lands, the way every path in the
  admin configuration is.
- **The seam's encoding.** JSON as loop zero carries it, provisionally, per
  the same election `weaver-types-Spec` section 4.3 records for the decode
  seam: reconsidered when real traffic is measurable, and a build that has
  produced that traffic and not reconsidered has an open election reading
  as settled.

[no-engine-ruling]:
https://github.com/toddwbucy/WeaverAgent/pull/230#issuecomment-6333210363
