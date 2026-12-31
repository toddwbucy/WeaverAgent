Read from toddwbucy/WeaverAgent at ffb674017a90a0000808832e98da15556c3585bd, docs/crates/weaver-types/weaver-types-Spec.md, section 2.1, byte for byte from its heading to the next section's.

### 2.1 The schema file

**The agent owns its schema, and nothing on the agent's side changes it**, on the
operator's ruling of 2026-12-11: "the agent owns it own schema. HOWEVER that schema is
created by weaverweb and is stored in weaver web as a versioned number file that can be
reused for other agents ... we do not allow the agent to edit its own schema". Weaver
Web writes the file, admin lays it in the agent's territory once, and no verb replaces
it. **A changed schema is a new agent**, on the operator's ruling of the same date ("a
changed schema makes a new agent"): no schema migrates in place, and a fork is
always a new agent, with the schema and the state brought into it. **The tee's filter
is part of the schema**, on the operator's ruling of the same date ("changing what the
tee filters are is a change to the schema, so yeah, a new agent"), so the election is
the file's `[election]` and not the declaration's (section 2). The loop supplies no part
of the schema: it supplies no table and no SQL, and its `write` and `read` land where
`weaver-coordinator-loop-contract` section 2.2 lands them.

**The declaration binds the file by digest, and admin writes the binding.** Weaver Web
writes no agent file, on the planning seat's note of 2026-12-11 on a measurement of
Weaver Web: it hands over the file's bytes and names their sha256, version and origin.
So the declaration's `[state-schema]` is written on the agent's side, and admin is its
one writer: `lay-schema` writes both the laid file and the table, or refuses
(`weaver-admin-Spec` section 4, the schema, laid). A new agent's declaration carries no
table, and its absence means no schema is laid yet (section 2). The table is
`StateSchema`, closed at three members, every one required where the table stands:

```rust
pub struct StateSchema {
    pub sha256: String,
    pub version: u64,
    pub origin: String,
}
```

`sha256` is the SHA-256 of the file's bytes as laid, 64 lowercase hexadecimal
characters. **There is no canonical form**: no party reformats, re-renders or
normalizes the file before digesting it, so Weaver Web digests the bytes it wrote and
admin digests the bytes it reads, and the two agree exactly where the bytes do (Weaver
Web's seventh ask). `version` is Weaver Web's number for the file, an integer from 1 to
2^63 - 1, the largest TOML holds, recorded and never ordered by the agent. `origin`
names the producer's template, a string of 1 to 255 bytes, each a printable ASCII byte
(0x20 to 0x7E), recorded and never resolved: Weaver Web's identity for a template with
its numbered version is one such string, so an agent's declaration names the template
its schema came from and a fork can find it (Weaver Web's sixth ask). The lay's frame
carries the three under the same rules (`weaver-admin-operator-contract` section 8.16),
and admin writes them as the frame names them. A key outside the three refuses
`UnknownField` naming `state-schema.<key>`, a missing member refuses `MissingField`
naming `state-schema.<member>`, and a value outside its rule refuses `BadValue` naming
`state-schema.<member>` as well. A serving declaration may carry the table or not, and a diagnostic one
carrying it refuses (section 2). This crate holds no digest (section 1), so whether the
laid bytes match `sha256` is admin's judgment, made at the lay and at every serving and
`Seeding` inventory (`weaver-admin-Spec` section 4), and the `load` event names the
three members (`weaver-trace-Spec` section 3).

**The file is `schema.toml`: TOML in the declaration's 1.0 grammar, UTF-8, at most 65536
bytes.** Its parse takes the bytes, so the bound and the encoding are judged before the
grammar is, and returns the whole file or a typed error, as `parse` does:

```rust
pub fn parse_schema(source: &[u8]) -> Result<SchemaFile, ConfigError>

pub const TRACE_KINDS: [&str; 36];

impl SchemaFile {
    pub fn carried(&self) -> Vec<ElectedKindConfig>;
    pub fn access(&self, name: &str) -> TableAccess;
}

pub struct SchemaFile {
    pub about: Option<String>,
    #[serde(default)]
    pub table: Vec<DeclaredTable>,
    pub election: Option<StateElection>,
    #[serde(default)]
    pub query: Vec<NamedQuery>,
    #[serde(default)]
    pub append: Vec<NamedAppend>,
    #[serde(default)]
    pub write: Vec<NamedWrite>,
    #[serde(default)]
    pub rule: Vec<TraceRule>,
}

pub struct DeclaredTable {
    pub name: String,
    pub about: Option<String>,
    pub key: TableKey,
    pub column: Vec<DeclaredColumn>,
    pub search: Option<TableSearch>,
    #[serde(default)]
    pub access: Option<TableAccess>,
}

pub enum TableAccess {
    Open,
    Adds,
    Read,
    Hidden,
}

pub struct TableSearch {
    pub name: String,
    pub columns: Vec<String>,
    #[serde(default)]
    pub tokenizer: SearchTokenizer,
}

pub enum SearchTokenizer {
    Unicode61,
}

#[serde(untagged)]
pub enum TableKey {
    One(String),
    Two([String; 2]),
}

pub struct DeclaredColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: ColumnType,
    pub required: bool,
    pub about: Option<String>,
}

pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

pub struct NamedQuery {
    pub name: String,
    pub about: Option<String>,
    pub sql: String,
    #[serde(default)]
    pub parameters: Vec<QueryParameter>,
    #[serde(default)]
    pub translate_returns: bool,
}

pub struct NamedAppend {
    pub name: String,
    pub about: Option<String>,
    pub table: String,
    pub binding: Vec<AppendBinding>,
}

pub struct AppendBinding {
    pub column: String,
    pub input: AppendInput,
}

pub enum AppendInput {
    Received,
    Noun,
    Turn,
    Time,
    Origin,
}

pub struct NamedWrite {
    pub name: String,
    pub about: Option<String>,
    pub does: WriteAction,
    pub table: String,
    pub takes: Vec<String>,
}

pub enum WriteAction {
    Add,
    Change,
    Remove,
}

pub struct TraceRule {
    pub name: String,
    pub about: Option<String>,
    pub kind: String,
    pub table: String,
    #[serde(default, rename = "match")]
    pub conditions: Vec<RuleCondition>,
    pub copy: Vec<RuleCopy>,
}

pub struct RuleCondition {
    pub path: String,
    pub equals: RuleValue,
}

#[serde(untagged)]
pub enum RuleValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

pub struct RuleCopy {
    pub column: String,
    pub path: String,
}

pub struct QueryParameter {
    pub name: String,
    #[serde(rename = "type")]
    pub parameter_type: ParameterType,
}

pub enum ParameterType {
    Text,
    Integer,
    Boolean,
}
```

The file's keys are kebab-case and its enums' spellings lowercase, as the declaration's
are, and `StateElection` and `ElectedKindConfig` are section 2's types unchanged, parsed
here from `[election]` rather than from the declaration. A file past 65536 bytes, or
whose bytes are not UTF-8, refuses `Malformed` naming no field. A key no member names
refuses `UnknownField` naming it, at the top level and inside every table alike. Every
refusal inside a list names its place by index from zero, as `identity.<n>.role` does:
`table.<n>.column.<m>.type`, `table.<n>.search.columns.<m>`,
`query.<n>.parameters.<m>.name`, `append.<n>.binding.<m>.column`,
`rule.<n>.copy.<m>.path`.

**A name is an identifier**: a lowercase ASCII letter, then at most 62 lowercase ASCII
letters, digits or underscores, `[a-z][a-z0-9_]{0,62}`. The rule holds every table,
column, query, append, write, rule and parameter name, and a name outside it refuses `BadValue`
naming the member. Table names are unique in the file, and with them the names of the
tables' search indexes (below), column names unique in their table, parameter names
unique in their query, and query, append, write and rule names unique in the file together,
since a behaviour row's `action` names a query or an append
(`state-management-spec-15` section 3). A second use refuses `BadValue` naming the
second. **A table never takes a name the store holds
for itself**: `event`, `field`, `message`, `part`, `measurement`, `series` and
`turn`, the store's own tables, `event_run_turn`, `event_kind_sequence`, `part_event`
and `series_event`, its indexes, which share the tables' namespace, and any name
beginning `sqlite_`, the engine's, or `field_elected_`, the election's indexes
(`weaver-state-Spec` section 3). **`turn` joined the store's own tables in Spec
15's act** (2026-12-17), so a schema laid before it that declares a table `turn` no
longer parses: admin's inventory refuses its load by this parse, and the member's
reparse refuses it `schema-refused: file` behind it. Such an agent is recreated with
the table renamed, since no old layout is carried forward (the operator's ruling of
2026-10-08).
**Nor `json_each` or `json_tree`**: a declared table of
either name shadows the table-valued function a named query may read, so a query that
calls it no longer prepares and the agent could not open. **Nor `file`**: the member
answers `schema-refused: file` where the file itself does not stand and
`schema-refused: <table>` where a table does not (`weaver-state-Spec` section 3), so
a table named `file` would give the first two meanings. **Nor a name the cutover
engine's catalog creates**:
state-content/1's tables `store_meta`, `content_block`, `statement_binding`,
`binding_noun`, `pair_event`, `tool_pair`, `span`, `span_prefix`, `span_member`,
`observation_run`, `operation_observation`, `plan_revision`, `plan_category`,
`plan_group`, `plan_step` and `plan_group_step`, its indexes `binding_verb`,
`binding_condition`, `noun_value`, `pair_statement`, `pair_open`, `span_open_root`,
`span_open_child`, `span_task_prompt`, `span_parent`, `plan_one_unfinished` and
`plan_one_active`, and state-content/2's tables `governing_version` and
`governing_current` (the state-management `weaver-state-Spec-amendment`, STATE-SCHEMA,
STATE-OBSERVATION-SCHEMA, STATE-PLAN-SCHEMA and STATE-GOVERNING). **They are reserved
before the cutover lands** because a changed schema is a new agent and nothing
migrates: a schema laid today is the one the agent stands after the cutover too, so a
template must not collide with the cutover's catalog, where no rename could ever reach
it. Each refuses `BadValue` naming `table.<n>.name`. A
name that is an SQL keyword is not refused here, and the member stands every declared
name quoted.

**A key read as a table's part** is the floor's, so admin and the member read it alike
(`weaver-admin-Spec` section 4, step 2, the operator's ruling of 2026-12-14). A key that
is a declared table's name is that table's first part. One that is a declared table's
name, a `.` and a number from `2`, in decimal with no leading zero and within 2^32 - 1, is
a further part. One that is a declared table's name, a `.` and any other digits is
malformed, which admin refuses. Every other key is no part. A name holds no `.`, so no
key is both a table's name and a part.
**A part's value read for its count** is the floor's too, on the operator's pick of
2026-12-15. A value that is an object is exactly `parts`, a non-negative integer, and
`rows`, the rows as written, and an object of any other members is refused. Any other
value is the part's rows, stating no count. Admin judges whether a count may stand and
what it must be, and the member takes a count on a table's first part alone.

**A table is a name, an `about`, one key and its columns**, from 0 to 32 tables a file.
Each table has 1 to 32 columns. A column has a `name`, a `type`, a `required` flag and
an `about`. `type` is one of four, any other value refusing `BadValue` naming
`table.<n>.column.<m>.type`: `text`, a UTF-8 string, `integer`, a signed 64-bit integer
from -2^63 to 2^63 - 1, the engine's range, narrower than the write grammar's -2^63 to
2^64 - 1, `boolean`, true or false, and `json`, a value under the loop's write grammar
(`weaver-coordinator-loop-contract` section 2.2) held as its compact spelling, the spelling
that section names, so a value of any shape the loop could write is carried whole
(Weaver Web's second ask). `required` is a plain flag and nothing else: where it is true
the column is `NOT NULL`, and where it is false a row may leave the column without a
value, so a reader draws "required" without parsing an expression (Weaver Web's third
ask). It is itself required: an absent `required` refuses `MissingField` naming it, the
flag defaulting to neither. **`key` names one of the table's columns, or two**, which
are the table's key, unique in it and the one index it carries. A key of two columns is
a list of two names, `key = ["verb", "noun_kind"]`, on the operator's design of
2026-12-14 for the tables of `state-management-spec-15`, which key five of them by two
columns (that Spec's section 8). It is added by addition: a file whose keys are each one
name reads as before. A key naming no column of the table, a column whose `required` is
false, or one column twice, refuses `BadValue` naming `table.<n>.key`, and so does a
list of any length but two (Weaver Web's first ask, widened by two). The grammar holds
no check expression, default, foreign key, trigger, view or index beyond the key, and a
later act
adds any of them by addition. The store stands each table `STRICT`, with a check holding
a `boolean` column to 0 and 1 and one holding a `json` column to well-formed JSON, its
own spelling of the four types and not a check expression of the file's
(`weaver-state-Spec` section 3).

**A table states what a running agent may do to it, its `access` member**, on the
operator's ruling of 2026-12-28 that tables whose state is to be kept stable, safety and
alignment among them, are changed by the operator alone, and that some are not read
directly either. The word is one of four, any other value refusing `BadValue` naming
`table.<n>.access`:

- `open`: rows are added, changed, removed and read.
- `adds`: rows are added and read.
- `read`: rows are read.
- `hidden`: no query reads the table or its search index, and nothing writes it. The
  coordinator loop may read it to apply the operator's rules, and then what it records
  of such a row names it by its key and never by its text.

**A table that states none is `read`**, and `adds` where the same file lays an append or
a rule for it, so a file laid before the member reads as it did. A prepared write
(below) gives no such leave: its table states its `access`. **The nine tables below and
`queries` are `read` or `hidden` alone.** The access binds the running agent, its loop
and its tools. The operator's installs, which run while the agent is unloaded, replace a
table's rows whatever its `access`. The file is judged whole: an append on a table that
takes no row refuses `BadValue` naming `append.<n>.table`, a rule `rule.<n>.table`, and
a write its table's `access` does not take `write.<n>.table`. **The state member holds
it**, at the proof and in every run (`weaver-state-Spec` section 3), so no loop and no
coordinator loop is trusted with it. An older parse refuses a file that carries the
member, `UnknownField` naming it, so an agent takes the binaries before the schema.

**A table may carry one search index, its `search` member**, on the operator's approval
of 2026-12-24 that state holds a full-text table: `[table.search]`, a `name`, its
`columns` and a `tokenizer`. The index is the engine's FTS5 table over the table's
rows, which the member stands and keeps (`weaver-state-Spec` section 3), and a named
query reads it by its name, `<name> MATCH :q`. It is added by addition: a file whose
tables carry none reads as before. A `search` that is no table refuses `BadValue`
naming `table.<n>.search`, a key outside the three `UnknownField` naming
`table.<n>.search.<key>`, and an absent `name` or `columns` `MissingField` naming it.
Every other refusal is `BadValue`:

- `name` is held to a table's own rule, the names the store holds for itself included,
  and is neither `rank` nor `rowid`, which the engine keeps for itself in every index,
  else the refusal names `table.<n>.search.name`. A table may be named either. The index
  stands in the tables' namespace, so table and index names are unique in the file
  together, a second use naming the second.
- **The engine holds five names beside each index**, its shadow tables:
  `<name>_data`, `<name>_idx`, `<name>_content`, `<name>_docsize` and `<name>_config`.
  No table and no index of the file takes one of them, and none of them is a name the
  store holds for itself, else the refusal names `table.<n>.search.name`, the index
  whose shadow name it is.
- `columns` lists 1 to 32 of the table's columns, the text the index holds, a list
  outside that bound naming `table.<n>.search.columns`. Each entry names a `text`
  column of the table, once, and none is `rank`, `rowid` or the index's own `name`,
  which the engine keeps for itself in every index, else the refusal names
  `table.<n>.search.columns.<m>`.
- `tokenizer` is `unicode61` and nothing else, `unicode61` where the file does not
  state it, any other value naming `table.<n>.search.tokenizer`. It is the engine's
  default, it is given no argument, and it splits text at Unicode's separators and
  punctuation and folds case, so what a word matches is a function of the text alone.
  The others are left out on purpose: `porter` stems English and changes what a word
  matches, `trigram` indexes every three characters and multiplies the store, `ascii`
  is `unicode61` without Unicode, and a tokenizer's arguments are free text inside a
  statement. A later act adds one by addition.
- **The table's key is one `integer` column**, by which the index holds each row, and
  the table is none of the nine below, each naming `table.<n>.search`.
- **No append and no rule names a searched table**, naming `append.<n>.table` or
  `rule.<n>.table`: the member proves each one's `INSERT` under an authorizer that
  admits that one table alone, and a searched table's `INSERT` writes its index too
  (`weaver-state-Spec` section 3). So a searched table's rows are Install state's, and
  a query that reads its index answers no mark (`weaver-state-Spec` section 4). An
  append or a rule into a searched table is a later act's, with the mark its index's
  readers then owe.

A searched table, and a query that answers the passages a search finds:

```toml
[[table]]
name = "docs"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "title"
type = "text"
required = true

[[table.column]]
name = "body"
type = "text"
required = true

[table.search]
name = "docs_search"
columns = ["title", "body"]

[[query]]
name = "find_docs"
sql = """
SELECT d.title, snippet(docs_search, 1, '[', ']', '...', 16)
FROM docs_search JOIN docs d ON d.id = docs_search.rowid
WHERE docs_search MATCH :q ORDER BY docs_search.rank"""
parameters = [{ name = "q", type = "text" }]
```

**`[election]` is `[state-election]`'s grammar unchanged**: `all-kinds` and `keys`, each
`keys` entry a `kind` and its `paths`, both members required where the table stands, and
its absence the default election (section 2). A declaration's former `[state-election]`
moves into the file without translation and reads the same there (Weaver Web's fifth
ask). **Its rendering is at most `SCHEMA_ELECTION_BOUND`, 8192 bytes** of the compact
JSON the enter carries (`weaver-admin-coordinator-contract` section 3), refusing `BadValue`
naming `election` past it. The table is measured as its own two members, `all-kinds`
and `keys`, as it was before the election held `carried`, so a file that laid before
the rules lays still: the empty `carried` the enter writes beside them, 13 bytes, is
counted against no file that lays no rule. The election rides every serving and
`Seeding` enter under
the 64 KiB envelope, whose widest form without it measured 34003 bytes, and a laid
schema is never replaced, so the bound is judged at the lay and keeps every enter
inside the envelope with room.

**A query is a name, an `about`, one statement and its parameters**, from 0 to 32
queries a file. `sql` is one `SELECT` statement, which the member proves below, its text
1 to 8192 bytes, carrying no control character but tab, line feed and carriage return.
`parameters` lists the named parameters the statement takes, each a `name` under the
identifier rule and a `type`, `text`, `integer` or `boolean`, and the statement
references each as `:name` and holds no other parameter: an anonymous `?`, a numbered
`?N`, an `@name` or a `$name` fails the member's proof below. Absent, `parameters` is
the empty list, a query that takes none. The loop names a declared query and never
supplies SQL. The loop's `query` ask runs one and states what it answers
(`weaver-coordinator-loop-contract` section 2.2, row 10).

**A query's `translate_returns`, the file's key `translate-returns`, is a boolean,
`false` where the query does not state it**, on the operator's pick of 2026-12-16 at
16:38 UTC: whether a named query's answer marked `external` is put into STE before the
lookup reads it, where a behaviour row runs the query as its action
(`state-management-spec-15` VB-ORIGIN and VB-TOOLS). The parse judges it a boolean and
nothing more, and a loop's `query` ask never reads it.

**An append is a name, an `about`, one declared table and its bindings**, from 0 to 32
appends a file, on the operator's approval of 2026-12-16 at 01:06 UTC that an action
row may append to the agent's own declared tables through a pre-written action
(`state-management-spec-15` VB-APPEND). It is no free SQL: the file carries no
statement, and the member builds the one `INSERT` from the bindings
(`weaver-state-Spec` section 3).
- `table` names a declared table of the file, else `BadValue` naming
  `append.<n>.table`. It names none of the nine tables below nor `queries`, else
  `BadValue` naming it, so a running agent never changes its own vocabulary, rules,
  tools, settings or routes.
- `binding` lists, for each column the append fills, the input it binds. **A loop's
  `change_state` hands over the columns bound to `received` or `noun`, by their column
  names**, and the coordinator loop fills the others. For an action, the inputs are:
  `received`, the action's received text; `noun`, the matched noun; `turn`, the turn's
  identity, spelled `<run>/<turn>`;
  `time`, the UTC time of the append; and `origin`, the origin the coordinator loop
  computes (`state-management-spec-15` VB-ORIGIN). Each input is a string, so each bound
  column is a `text` column, and a column of another type refuses `BadValue` naming
  `append.<n>.binding.<m>.column`. A column bound twice, or naming no column of the
  table, refuses the same way. An input may be bound to more than one column.
- **The table carries a required `text` column named `origin`, and the append binds
  it to the input `origin`**, else `BadValue` naming `append.<n>.binding`. Every other
  required column of the table but its key is bound too, else the same refusal, so no
  append can fail for a column it leaves empty.
- **The table's key is one `integer` column**, else `BadValue` naming
  `append.<n>.table`, **and no append binds it**: a binding names a `text` column, so a
  binding naming the key refuses naming `append.<n>.binding.<m>.column`. The store
  assigns the key, as the engine's rowid (`weaver-state-Spec` section 3), so two appends
  in one turn never collide on a key, as they would on a key bound from the turn's
  identity.
- **Which appends a supervisory rule may name** is the laying's, not the parse's: a rule
  has no single matched noun and receives no text but the turn, so `install-state`
  refuses a rule whose append binds `noun`, or binds `received` where the rule's
  `receives` is not `turn` (`state-management-spec-15` VB-APPEND and section 4).

**A prepared write is a name, an `about`, what it `does`, one declared table and the
columns it `takes`**, from 0 to 32 writes a file, on the operator's approval of
2026-12-28. It carries no SQL: the member builds the one statement (`weaver-state-Spec`
section 3). It reaches one row and never more. **A loop's `change_state` runs one by its
name**, as it runs an append (`weaver-coordinator-loop-contract` section 2.2), and a
behaviour row's `append` names an append alone. Each refusal is `BadValue` unless said:

- `does` is `add`, `change` or `remove`, naming `write.<n>.does`.
- `table` names a declared table of the file, none of the nine below nor `queries`, with
  no search index, whose `access` takes the write: `open` for each of the three, `adds`
  for an add alone. It carries three required `text` columns outside its key, `turn`,
  `at` and `origin`, which the coordinator loop fills in an add and a change: the turn's
  identity, the UTC time and the origin it computes. Each failure names
  `write.<n>.table`.
- `takes` lists the columns the caller hands over, each a `text` or `integer` column of
  the table, once, and none of the three, naming `write.<n>.takes.<m>`.
- **An add takes the table's key and every other required column**, except that a key of
  one `integer` column is the store's to assign and is never taken. **A change takes the
  whole key and one column more at least**, and sets the columns beside the key. **A
  remove takes the whole key and nothing else.** Each failure names `write.<n>.takes`.
- A table a write names takes no rule, naming `rule.<n>.table`. It may take an append.

```toml
[[write]]
name = "change_note"
about = "Another text for one note."
does = "change"
table = "notes"
takes = ["id", "note"]
```

**A named query that reads a table some append or prepared write names selects that
table's `origin` column**, so the origin comes back out with every row a running agent appended
(`state-management-spec-15` VB-APPEND). The column is for the reader: the answer's
trust is the mark the member names beside it, since a compound, a join or an aggregate
can put other text under that column (`weaver-state-Spec` section 4). The parse cannot
read a statement, so this is the member's proof at open (`weaver-state-Spec` section 3),
and admin refuses the
laying before the member opens where its own reading of the statement finds the table
named and the column not selected (`weaver-admin-Spec` section 4).

**A rule is the operator's trace filter**: a name, an `about`, one event kind, from 0
to 8 conditions on the event's members, one declared table and the columns it copies,
from 0 to 32 rules a file (`SCHEMA_RULE_BOUND`), on the operator's approval of
2026-12-17 that state fills itself from the trace (`state-management-spec-16`). The
state member runs every rule as it lands each line, so the loop never runs one
(`weaver-state-Spec` section 4). It is no free SQL: the member builds the one `INSERT`
from the copies, as it does an append's. The parse judges, each refusal `BadValue`:

- `kind` is one of `TRACE_KINDS` and none of `save_point`, `admin.act`, `tool.files`,
  `state.write`, `state.append`, `state.change`, `state.remove`, `state.clear` and
  `state.filtered`,
  naming `rule.<n>.kind`
  (`state-management-spec-16` TF-RULE and TF-WRITE). **`TRACE_KINDS` is the trace's
  vocabulary as the floor holds it**, the forty-six spellings of `weaver-trace-Spec`
  section 3: `load`, `unload`, `session.closed`, `turn.started`, `turn.closed`,
  `flush`, `elision`, `refusal`, `message.system`, `message.user`,
  `message.assistant`, `message.tool_result`, `tool.call.started`,
  `tool.call.completed`, `fault`, `model.request`, `model.output`, `model.field`,
  `model.measurement`, `model.context`, `classify.request`, `classify.output`,
  `recall`, `message.restored`, `score`, `save_point`, `model.unrecovered_call`,
  `loop.ask`, `state.write`, `admin.act`, `turn.path`, `match`, `state.clear`,
  `state.append`, `conversation.set`, `state.filtered`, `state.change`,
  `state.remove`, `reply.ended`, `replay.fed`, `replay.changed`,
  `tool.files`, `consult.request`, `consult.output`, `fork.opened` and
  `fork.closed`. Weaver Web checks a rule against this list before it lays one. The
  floor
  links no trace crate, so a test in `weaver-coordinator`, which links both, pins the
  list to the trace's kinds, and the coordinator loop judges each rule's kind again at
  the enter (`weaver-coordinator-Spec`
  section 6.1).
- `match` holds at most 8 conditions (`RULE_MATCH_BOUND`), naming `rule.<n>.match`.
  Each `path` is the election's dotted path grammar (section 2), not empty and with no
  empty segment, naming `rule.<n>.match.<m>.path`, and `equals` a string, an integer or
  a boolean.
- **A payload path only where the tee can carry it**, naming the path: a rule on
  `turn.path` or `match` names no payload path, in a condition or a copy, since no
  election carries their payloads (`weaver-trace-Spec` section 3), and a rule on
  `message.system` names no dotted payload path, since a turnless `message.system`
  crosses as top-level pairs (`weaver-trace-Spec` section 11). No kind's payload holds a
  member `envelope`, so on any kind a condition's path that begins there refuses, and a
  copy's that is none of the envelope's five.
- `table` names a declared table of the file, none of the nine tables below nor
  `queries`, and no
  table an append names, naming `rule.<n>.table`. So a table takes rows from rules or
  from appends, never both. The table's key is one `integer` column. It carries three
  required `text` columns, `event_run`, `event_sequence` and `origin`, which the member
  fills, `origin` with the mark `filter` (`state-management-spec-16` TF-ROW), and every
  other required column but the key has a copy, each failure naming `rule.<n>.table`.
- Each `copy` names a column of the table once, not the key and not one of the three
  the member fills, naming `rule.<n>.copy.<m>.column`. Its `path` is a payload path in
  the same grammar, or one of `envelope.session`, `envelope.run`, `envelope.turn`,
  `envelope.kind` and `envelope.sequence`, naming `rule.<n>.copy.<m>.path`.
- **The election with `carried` stays within `SCHEMA_ELECTION_BOUND`**, naming `rule`,
  judged where the file lays a rule: the whole rendering the enter carries, the
  operator's two members and `carried` beside them.
  `SchemaFile::carried` resolves `carried` from the rules: for each kind a rule names,
  one entry with every payload path its rules' conditions name, then every other its
  copies name, each in the order the rules first name them. The conditions go first
  because the tee spends a frame's bound in this order (`weaver-trace-Spec` section 11),
  so a copy is left out before a condition is. `StateElection`'s `carried` member holds it, empty
  where the file lays no rule. The file's `[election]` never names `carried`, and one
  that does refuses `UnknownField`. Admin resolves it at the inventory by that one
  function (`weaver-admin-Spec` section 4, `state-management-spec-16` TF-CARRY), and
  `keys` is unchanged by it, so the operator's election means what it meant.

`SCHEMA_RULE_BOUND`, `RULE_MATCH_BOUND` and `TRACE_KINDS` are this crate's constants,
beside `SCHEMA_APPEND_BOUND`. How a copied value meets its column's type, and what a
refused row records, is the member's (`state-management-spec-16` TF-RUN and TF-RECORD).
A named query that reads a rule's table selects its `origin` column under the same proof
and admin reading as one that reads an append's table, above.

**The nine tables have one shape in every agent**, on the operator's rulings of
2026-12-16 that they are ordinary declared tables the coordinator loop reads at load
(`state-management-spec-15` VB-TABLES): `vocabulary`, `gate_input`, `state_output`,
`model_output`, `supervisory`, `risky_words`, `tools` and `settings`, the eight
vocabulary tables, and `routes`. The parse holds each one a file declares to exactly
these columns, in any order, with these types, these keys and these `required` flags
(a column marked `?` may be left without a value, and every other is required), a key
of two columns in the order the table names them, `word` then `part`, `verb` then
`noun_kind`, and `word` then `risky_verb`, so the store builds the same key in every
agent, and
refuses any other column, type, key or flag with `BadValue` naming the table's member
that differs:

| Table | Key | Columns |
| --- | --- | --- |
| `vocabulary` | `word`, `part` | `word` text, `part` text, `forms` json `?`, `sense` text `?`, `kind` text `?`, `rule_id` text `?`, `disposition` text `?`, `scheme` text `?` |
| `gate_input`, `state_output`, `model_output` | `verb`, `noun_kind` | `verb` text, `noun_kind` text, `action_kind` text, `action` text `?`, `receives` text, `window` integer `?`, `saves` text `?`, `side_effects` json, `chains_to` json |
| `supervisory` | `id` | `id` text, `conditions` json, `action_kind` text, `action` text `?`, `receives` text, `saves` text `?`, `side_effects` json, `approved_by` text, `approved_at` text |
| `risky_words` | `word`, `risky_verb` | `word` text, `risky_verb` text, `source` text |
| `tools` | `name` | `name` text, `script` text, `sha256` text, `side_effects` json, `placement` text, `translate_returns` boolean, `timeout_ms` integer, `approved_by` text, `approved_at` text |
| `settings` | `name` | `name` text, `value` integer |
| `routes` | `position` | `position` integer, `caller_kind` text, `caller` integer, `loop` text, `approved_by` text, `approved_at` text |

- **The eight vocabulary tables stand together or not at all.** A file that declares
  some of them and not all refuses `BadValue` naming `table`. A refusal carries its kind
  and its field and no message, so it does not name the table missing. A file with none
  of them reads, and its loops' lookups find no row.
- **The parse does not refuse a file that declares no `routes`.** Every schema laid
  from version 9 declares it (`state-management-spec-15` VB-ROUTE), but a laid file is
  parsed at every inventory, and a file laid without `routes` must still read so that
  its agent can be replaced as a new one. Admin's `lay-schema` refuses such a file
  where its frame asks for `routes`, on a connection of version 9, and a serving
  inventory refuses it once D1 lands, each naming `routes` (`weaver-admin-Spec` section
  4). The floor holds that judgement too, so both read it alike:
  `SchemaFile::declares_routes`.
- **The values in their rows are the laying's checks**, not the parse's
  (`state-management-spec-15` sections 1, 2, 3, 4 and 7). The floor holds those checks
  as one pure module, so admin at the laying and the coordinator loop at load run the
  same ones and no organ links another. `check_tables` takes the laid schema, the nine
  tables' rows by table name, the agent's uid and the groups that uid holds, and the
  occasion, the laying or a load naming the laid loops. It answers the first refusal,
  judging sections 1 and 2, then the `tools` rows of section 7, which the behaviour
  checks read, then sections 3 and 4, then `settings`: the table, the row by its place
  in the table's rows (none for an empty `routes` at load), and the check
  (`TablesCheck`). A check reaches an operator by its name, `TablesCheck::wire_name`,
  the variant's in snake case (`route_own_principal`, `spelling`), and a check of one
  column names it by `TablesCheck::column`: `spelling`, `approval` and `pair_word`
  theirs, and `origin` its own. `origin` is admin's check beside the nine, of a row a
  named append's table carries (`weaver-admin-Spec` section 4), which the floor names so
  that one list holds every check an operator meets.
  `GROUP_ROUTES_BOUND`, 16, is the floor's, which the routes check counts `group` rows
  against and the gate's line bound is derived from (`GroupRoutes`, naming the
  seventeenth `group` row). **The
  `tools` digest is the caller's**, on the planning seat's acceptance of 2026-12-16: the
  caller hands its SHA-256 of a script's bytes, as lowercase hexadecimal, and the floor
  compares it with the row's `sha256`, so the floor's dependency set stays the four
  crates of section 1. Admin and the coordinator loop link `sha2` already.
- **An approval's two values have one form** in `routes`, `supervisory` and `tools`
  alike, on the planning seat's acceptance of 2026-12-16: `approved_at` is RFC 3339 in
  UTC with `Z` and whole seconds, `YYYY-MM-DDTHH:MM:SSZ`, exactly 20 bytes and a real
  calendar time, and `approved_by` is 1 to 255 printable ASCII bytes, as `origin` is.
  The floor holds both rules, `approved_at_admitted` and `approved_by_admitted`, for
  the laying's checks.
- **They count among the 32 tables a file may declare.** A file of the nine leaves 23
  for the agent's own.

**`queries` stands beside the nine with one shape too**, on the operator's approval of
2026-12-28 (`state-management-spec-15` VB-QUERIES): the key `name`, then `purpose` text,
`words` json, `statement` text, `parameters` json, `most_rows` integer, `sql` text,
`translate_returns` boolean, `frame` text, `approved_by` text and `approved_at` text,
every one required but `frame`. The parse holds it to that shape as it holds the nine,
so a file that declares a `queries` of another shape refuses `BadValue`. The name is so
taken from this version on: a schema laid before it with a table of its own called
`queries` no longer reads, and its agent is made again under another table name. It is
declared or not whatever else is, and it counts neither among the eight nor for
`routes`. `FIXED_TABLES` lists it last, the order every list of these tables keeps.

`check_tables` judges its rows after the `tools` rows and before the behaviour rows,
which may name one. A `frame` is a `Spelling` refusal where it is empty, passes
`QUERY_FRAME_BOUND`, 1024 bytes of `prompt_escaped_length`, or holds a character
`prompt_admits` refuses. `row_queries` is that judgment alone, and answers the rows read
as named queries, so the member judges them by the same rule before it proves them. The
floor's checks are `spelling` for a column's value, `duplicate_key`, `approval`,
`query_name_taken` for a name the schema gives a query, and `queries_bound` for the 65th
row (`QUERIES_BOUND`, 64). Whether a row's text proves is the member's, since the floor
holds no engine.

**Every `about` is ignored by the agent and kept by the file** (Weaver Web's fourth
ask). The file's top-level `about` and each table's, column's and query's are optional
strings, absent meaning no sentence, and the parse judges each a string and nothing
more. No organ reads one: none reaches a table, a record or a prompt. The file keeps
them because the file is its bytes as laid and the digest covers them, so a copied file
carries its sentences, which Weaver Web shows.

**The parse judges the grammar, the bounds and the names, and the state member judges
what needs an engine.** Admin links no engine, so its judgment at the lay and at every
serving and `Seeding` inventory is this parse beside the digest. What the parse cannot
see is the member's at open, against the tables it stood (`weaver-state-Spec` section
3): each query prepares against the stood schema as exactly one statement under an
authorizer that allows only the `SQLITE_SELECT`, `SQLITE_FUNCTION` and
`SQLITE_RECURSIVE` actions and `SQLITE_READ` only of a table the laid schema declares, a
search index it declares, or the eponymous `json_each` and `json_tree`, or of the
store's own `turn`, `event`, `message` and `part` (the operator's ruling of 2026-12-16
at 18:43 UTC), never of its other tables or the engine's,
the engine reports it writes nothing and is no `EXPLAIN`, and the parameters it names
are exactly the declared ones, each spelled `:name`. So a recursive common table
expression, for which the engine raises `SQLITE_RECURSIVE`, proves, the table-valued
functions `json_each` and
`json_tree` are admitted as an `SQLITE_READ` of a table of that name, and a scalar
function such as `json_extract` as `SQLITE_FUNCTION`. Every other read is denied,
SQLite's `pragma_*` eponymous virtual tables among them (`pragma_table_info`,
`pragma_database_list`, `pragma_compile_options`), whose inner `PRAGMA` runs only when
the statement steps and so passes a proof that denies `SQLITE_PRAGMA` alone. The
authorizer is what holds a query to a `SELECT`, since the engine reports `ATTACH`,
`DETACH`, `BEGIN` and `SAVEPOINT` read-only. A query that fails any of these
refuses the open, naming the query. Admin judges a table's Install
state entry against the table's columns and its bound (`weaver-admin-operator-contract`
section 8.16).

**The bounds Weaver Web shows are five**, each of which it refuses before Install state
(Weaver Web's eighth ask): at most 32 tables a file, 32 columns a table and 32 queries a
file (and 32 appends, 32 writes and 32 rules a file, beside them), each refusing `BadValue` naming
the list, a file of at most 65536 bytes, and a table's Install state entry of at most
61440 bytes spelled, which is admin's (`weaver-admin-operator-contract` section 8.16)
and the same number as a `state.write` value's bound, since the `Seeding` run writes the
entry as one `state.write` (`weaver-trace-Spec` section 3). Admin judges the first four
at the lay and at every serving and `Seeding` inventory, by this parse, and the fifth at
Install state. The statement's 8192 bytes is a sixth bound, and the election's rendering
of 8192 bytes a seventh, both held by the same parse.

**Template 1 is the one entries table**, on the operator's ruling of 2026-12-11 that
existing agents' entries carry into a schema with one entries table: one table,
`entries`, keyed by `key`, with `value` a required `json`. An existing agent is
recreated under it. **Its entries are installed as keyed entries, and admin converts
none.** A row of a declared table is not found by a loop's `read`, which answers from
`event` and `field` by the write's key (`weaver-state-Spec` section 4), and a loop
finds a row by the named query ask (`weaver-coordinator-loop-contract` section 2.2). So the
recreated agent's entries are installed as keyed entries, keys that name no table, which
`read` finds as today, and they are rows of `entries`, found by the query `entry`
below, only where the operator or Weaver Web installs them so.
**An existing entry whose key is
a declared table's name is that table's rows**: Install state judges its value as the
table's rows, so under template 1 admin refuses an existing entry keyed `entries` whose
value is not an array of rows of `entries`, `PromptRefused` naming `entries`, before any
lock (`weaver-admin-Spec` section 4). So an agent holding such an entry is not carried
under template 1, since a loop that reads that key by `read` would lose it. Moving such
an agent (another key for the entry, another template, or a loop changed to find the
rows by a named query) is the operator's and Weaver Web's, and admin converts nothing.
The file in full, with the election
`deploy/create-agent.sh` writes and one query:

```toml
about = "Template 1: one entries table, a value under each key."

[[table]]
name = "entries"
about = "One value under each key."
key = "key"

[[table.column]]
name = "key"
type = "text"
required = true
about = "The entry's name."

[[table.column]]
name = "value"
type = "json"
required = true
about = "The entry's value, in its compact spelling."

[election]
all-kinds = true
keys = [
  { kind = "message.user", paths = ["content"] },
  { kind = "message.assistant", paths = ["content"] },
]

[[query]]
name = "entry"
about = "The value under one key."
sql = "SELECT value FROM entries WHERE key = :key"
parameters = [{ name = "key", type = "text" }]
```

Once admin lays it, the declaration carries its digest beside Weaver Web's two names for
it, the table admin appended:

```toml
[state-schema]
sha256 = "<64 lowercase hex of schema.toml as laid>"
version = 1
origin = "<the template's identity>"
```

