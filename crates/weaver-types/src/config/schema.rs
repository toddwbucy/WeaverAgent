//! **The agent's declared schema**, per `weaver-types-Spec` section 2.1, on the
//! operator's rulings of 2026-12-11: `schema.toml`, written by Weaver Web and
//! laid by admin into the agent's territory, holding the declared tables,
//! each with the search index it may carry, the tee's election, the named
//! queries, the named appends and the operator's trace filter rules. The
//! declaration binds it by digest in `[state-schema]` ([`StateSchema`]).
//!
//! The parse judges the grammar, the bounds and the names. What needs an
//! engine, a query's proof, is the state member's at open (`weaver-state-Spec`
//! section 3), since admin links no engine.

use serde::{Deserialize, Serialize};

use super::{ElectedKindConfig, StateElection};

/// **The declaration's binding of its schema file**, `[state-schema]`, per
/// `weaver-types-Spec` section 2.1: the file's sha256 as laid, Weaver Web's
/// number for it and the producer's template, each recorded and never resolved
/// by the agent. Admin is its one writer, by `lay-schema`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StateSchema {
    /// 64 lowercase hexadecimal characters, of the file's bytes as laid.
    pub sha256: String,
    /// 1 to 2^63 - 1, the largest TOML holds.
    pub version: u64,
    /// 1 to 255 bytes, each printable ASCII.
    pub origin: String,
}

/// **The schema file, parsed whole.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SchemaFile {
    pub about: Option<String>,
    #[serde(default)]
    pub table: Vec<DeclaredTable>,
    /// The tee's election, absent meaning the default election
    /// ([`StateElection::default`]), resolved by admin at inventory.
    pub election: Option<StateElection>,
    #[serde(default)]
    pub query: Vec<NamedQuery>,
    #[serde(default)]
    pub append: Vec<NamedAppend>,
    /// The prepared writes, 0 to [`SCHEMA_WRITE_BOUND`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub write: Vec<NamedWrite>,
    /// The operator's trace filter, 0 to [`SCHEMA_RULE_BOUND`] rules
    /// (`state-management-spec-16` TF-RULE).
    #[serde(default)]
    pub rule: Vec<TraceRule>,
}

impl SchemaFile {
    /// **What the tee carries for the rules**, apart from the operator's
    /// election (`weaver-types-Spec` section 2.1, `state-management-spec-16`
    /// TF-CARRY): for each kind a rule names, one entry with every payload
    /// path its rules' conditions name, then every other its copies name, each
    /// in the order the rules first name them. **The conditions go first**
    /// because the tee spends a frame's bound in this order: a path it leaves
    /// out is then a copy, whose row is refused on the record, before it is a
    /// condition, whose rule would pass the event by unseen. A copy of one of
    /// the envelope's five members names no payload path, so it adds none.
    /// Empty where the file lays no rule.
    /// Admin resolves [`StateElection`]'s `carried` by this one function, and
    /// the parse bounds its rendering.
    pub fn carried(&self) -> Vec<ElectedKindConfig> {
        let mut carried: Vec<ElectedKindConfig> = Vec::new();
        let mut name = |rule: &TraceRule, paths: &mut dyn Iterator<Item = &String>| {
            let at = match carried.iter().position(|entry| entry.kind == rule.kind) {
                Some(at) => at,
                None => {
                    carried.push(ElectedKindConfig {
                        kind: rule.kind.clone(),
                        paths: Vec::new(),
                    });
                    carried.len() - 1
                }
            };
            for path in paths {
                if !carried[at].paths.contains(path) {
                    carried[at].paths.push(path.clone());
                }
            }
        };
        for rule in &self.rule {
            name(
                rule,
                &mut rule.conditions.iter().map(|condition| &condition.path),
            );
        }
        for rule in &self.rule {
            let copies = rule.copy.iter().map(|copy| &copy.path);
            name(
                rule,
                &mut copies.filter(|path| !RULE_ENVELOPE_PATHS.contains(&path.as_str())),
            );
        }
        carried
    }

    /// **Whether the file declares `routes`**, which every laid schema does
    /// (`state-management-spec-15` VB-ROUTE). The parse reads a file without
    /// it, so that an agent laid before `routes` can be replaced as a new one,
    /// and admin's `lay-schema` and serving inventory refuse it by this
    /// judgment (`weaver-types-Spec` section 2.1).
    pub fn declares_routes(&self) -> bool {
        self.table.iter().any(|table| table.name == "routes")
    }

    /// **What a running agent may do to a declared table**, on the operator's
    /// ruling of 2026-12-28 (`weaver-types-Spec` section 2.1): the table's
    /// `access` where the file states one. Where it states none the table is
    /// read only, and [`TableAccess::Adds`] where the same file lays an append
    /// or a rule for it, so a file laid before the member reads as it did. A
    /// name the file declares no table under is [`TableAccess::Hidden`].
    pub fn access(&self, name: &str) -> TableAccess {
        let Some(table) = self.table.iter().find(|table| table.name == name) else {
            return TableAccess::Hidden;
        };
        table.access.unwrap_or_else(|| {
            let adds = self.append.iter().any(|append| append.table == name)
                || self.rule.iter().any(|rule| rule.table == name);
            if adds && fixed_table(name).is_none() {
                TableAccess::Adds
            } else {
                TableAccess::Read
            }
        })
    }
}

/// **What a running agent may do to a declared table**, on the operator's
/// ruling of 2026-12-28 (`weaver-types-Spec` section 2.1). The operator states
/// it in the file, the state member holds it, and nothing a running agent does
/// changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableAccess {
    /// Rows are added, changed, removed and read.
    Open,
    /// Rows are added and read.
    Adds,
    /// Rows are read.
    Read,
    /// No query reads the table and nothing writes it.
    Hidden,
}

impl TableAccess {
    /// Whether an append, a rule or an adding write may name the table.
    pub fn adds(self) -> bool {
        matches!(self, TableAccess::Open | TableAccess::Adds)
    }

    /// Whether a write may change or remove a row of the table.
    pub fn changes(self) -> bool {
        self == TableAccess::Open
    }

    /// Whether a named query may read the table.
    pub fn reads(self) -> bool {
        self != TableAccess::Hidden
    }
}

/// **A declared table**: a name, an `about`, one key and 1 to 32 columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DeclaredTable {
    pub name: String,
    pub about: Option<String>,
    /// The column or the two columns that key the table, each a required
    /// column of it.
    pub key: TableKey,
    pub column: Vec<DeclaredColumn>,
    /// The search index the table carries, if any ([`TableSearch`]).
    pub search: Option<TableSearch>,
    /// What a running agent may do to the table, as the file states it, read
    /// through [`SchemaFile::access`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<TableAccess>,
}

/// **A table's search index**, its `search` member, on the operator's
/// approval of 2026-12-24 (`weaver-types-Spec` section 2.1): the engine's
/// FTS5 table over the table's rows, read by `name` in a named query,
/// holding the `text` columns `columns` names. The member stands and keeps
/// it (`weaver-state-Spec` section 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TableSearch {
    /// The index's name, under a table's own rule and unique among the
    /// file's table and index names.
    pub name: String,
    /// 1 to 32 of the table's `text` columns, each once.
    pub columns: Vec<String>,
    /// `unicode61` where the file states none.
    #[serde(default)]
    pub tokenizer: SearchTokenizer,
}

/// **A search index's tokenizer**: `unicode61` and nothing else, the
/// engine's default with no argument, so what a word matches is a function
/// of the text alone. A later act adds one by addition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchTokenizer {
    #[default]
    Unicode61,
}

/// **The suffixes of the five names the engine holds beside each search
/// index**, its shadow tables: no table and no index of the file takes
/// `<index><suffix>`, and none is a name the store holds for itself
/// (`weaver-types-Spec` section 2.1).
pub const SEARCH_SHADOW_SUFFIXES: [&str; 5] = ["_data", "_idx", "_content", "_docsize", "_config"];

/// **The names neither a search index nor its columns take**, which the
/// engine keeps for itself in every index. A column never takes the index's
/// own name either. A table may be named so.
pub const SEARCH_RESERVED_NAMES: [&str; 2] = ["rank", "rowid"];

/// **A table's key**: one column's name, or a list of exactly two, on the
/// operator's design of 2026-12-14 for the tables of
/// `state-management-spec-15`, which key five of them by two columns. A file
/// whose keys are each one name reads as before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TableKey {
    One(String),
    Two([String; 2]),
}

impl TableKey {
    /// The key's columns, in the order the file names them.
    pub fn columns(&self) -> &[String] {
        match self {
            TableKey::One(column) => std::slice::from_ref(column),
            TableKey::Two(columns) => columns,
        }
    }
}

/// **A declared column**: `required` is a plain flag, `NOT NULL` where true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DeclaredColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: ColumnType,
    pub required: bool,
    pub about: Option<String>,
}

/// **A column's type**: `json` holds a value under the loop's write grammar,
/// kept as its compact spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

/// **A named query**: one `SELECT` in `sql` and the named parameters it takes,
/// each referenced as `:name`. The member proves it at open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct NamedQuery {
    pub name: String,
    pub about: Option<String>,
    pub sql: String,
    #[serde(default)]
    pub parameters: Vec<QueryParameter>,
    /// Whether an answer marked `external` is put into STE before the lookup
    /// reads it, where a behaviour row runs the query, on the operator's pick
    /// of 2026-12-16 at 16:38 UTC (`state-management-spec-15` VB-TOOLS).
    /// `false` where the file does not state it; a loop's `query` ask never
    /// reads it.
    #[serde(default)]
    pub translate_returns: bool,
}

/// **A named append**: one declared table and the inputs its columns bind, on
/// the operator's approval of 2026-12-16 at 01:06 UTC
/// (`state-management-spec-15` VB-APPEND). No SQL: the member builds the one
/// `INSERT` from the bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct NamedAppend {
    pub name: String,
    pub about: Option<String>,
    pub table: String,
    pub binding: Vec<AppendBinding>,
}

/// **One column an append fills, and the input it binds.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct AppendBinding {
    pub column: String,
    pub input: AppendInput,
}

/// **An append's inputs**, each a string: the action's received text, the
/// matched noun, the turn's identity, the append's UTC time, and the origin
/// the harness computes (`state-management-spec-15` VB-ORIGIN).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppendInput {
    Received,
    Noun,
    Turn,
    Time,
    Origin,
}

/// **A prepared write**, on the operator's approval of 2026-12-28
/// (`weaver-types-Spec` section 2.1): one row of one declared table added,
/// changed or removed. No SQL: the member builds the one statement from
/// `does`, `table` and `takes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct NamedWrite {
    pub name: String,
    pub about: Option<String>,
    pub does: WriteAction,
    pub table: String,
    /// The columns the caller hands over, each once. A change and a remove
    /// take the table's whole key, so each reaches one row at most.
    pub takes: Vec<String>,
}

impl NamedWrite {
    /// Whether a table of this `access` takes the write.
    pub fn admitted(&self, access: TableAccess) -> bool {
        match self.does {
            WriteAction::Add => access.adds(),
            WriteAction::Change | WriteAction::Remove => access.changes(),
        }
    }

    /// **What is wrong with the write over its table**, the parse's rule and
    /// the member's backstop to it. An add takes the key, unless the key is
    /// one `integer` column, which the store assigns, and every other required
    /// column. A change takes the whole key and one column beside it at least.
    /// A remove takes the key and nothing else. An add and a change write a
    /// table that carries the three columns the harness fills, and a table a
    /// remove names carries them too, so one table's rows are of one kind.
    pub fn fault(&self, table: &DeclaredTable) -> Option<WriteFault> {
        let filled = WRITE_FILLED_COLUMNS.iter().all(|filled| {
            table.column.iter().any(|c| {
                c.name == *filled
                    && c.required
                    && c.column_type == ColumnType::Text
                    && !table.key.columns().contains(&c.name)
            })
        });
        if !filled {
            return Some(WriteFault::Table);
        }
        let taken = |name: &String| self.takes.contains(name);
        let key = table.key.columns();
        let assigned = matches!(&table.key, TableKey::One(key) if table
            .column
            .iter()
            .any(|c| &c.name == key && c.column_type == ColumnType::Integer));
        let held = match self.does {
            WriteAction::Add => {
                table
                    .column
                    .iter()
                    .filter(|c| {
                        c.required
                            && !WRITE_FILLED_COLUMNS.contains(&c.name.as_str())
                            && !(assigned && key.contains(&c.name))
                    })
                    .all(|c| taken(&c.name))
                    && !(assigned && key.iter().any(taken))
            }
            WriteAction::Change => key.iter().all(taken) && self.takes.len() > key.len(),
            WriteAction::Remove => key.iter().all(taken) && self.takes.len() == key.len(),
        };
        (!held).then_some(WriteFault::Takes)
    }
}

/// Where a prepared write does not fit its table ([`NamedWrite::fault`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteFault {
    /// The table lacks one of the three columns the harness fills.
    Table,
    /// `takes` is not what the action needs.
    Takes,
}

/// **What a prepared write does to its one row.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WriteAction {
    Add,
    Change,
    Remove,
}

/// **The three columns an adding or a changing write fills itself**, each a
/// required `text` column of its table that no write takes: the turn's
/// identity, the UTC time and the origin the harness computes.
pub const WRITE_FILLED_COLUMNS: [&str; 3] = ["turn", "at", "origin"];

/// **A trace filter rule**, on the operator's approval of 2026-12-17
/// (`state-management-spec-16` TF-RULE): one event kind, the conditions an
/// event of it must meet, one declared table and the members the rule copies
/// into its columns. No SQL: the state member builds the one `INSERT` from the
/// copies and runs the rule as it lands each line, so the loop never runs one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TraceRule {
    pub name: String,
    pub about: Option<String>,
    /// One of [`TRACE_KINDS`], and none of the nine a rule never names.
    pub kind: String,
    pub table: String,
    /// The file's `match`: 0 to [`RULE_MATCH_BOUND`] conditions, every one of
    /// which must hold. Empty matches every event of the kind.
    #[serde(default, rename = "match")]
    pub conditions: Vec<RuleCondition>,
    pub copy: Vec<RuleCopy>,
}

/// **One condition of a rule**: a payload member by its dotted path, and the
/// value it must equal. A path absent from the event fails its condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RuleCondition {
    pub path: String,
    pub equals: RuleValue,
}

/// **What a condition compares with**: a TOML string, integer or boolean. It
/// holds where the member is a JSON value of the same type and equal value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RuleValue {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

/// **One column a rule fills, and the member it copies**: a payload path, or
/// one of the envelope's five members the tee carries, `envelope.session`,
/// `envelope.run`, `envelope.turn`, `envelope.kind` and `envelope.sequence`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct RuleCopy {
    pub column: String,
    pub path: String,
}

/// **A query's named parameter.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct QueryParameter {
    pub name: String,
    #[serde(rename = "type")]
    pub parameter_type: ParameterType,
}

/// **A parameter's type.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParameterType {
    Text,
    Integer,
    Boolean,
}

/// **A schema file's bound**, 65536 bytes, judged before its encoding.
pub const SCHEMA_FILE_BOUND: usize = 65_536;
/// **At most 32 tables a file.**
pub const SCHEMA_TABLE_BOUND: usize = 32;
/// **At most 32 columns a table.**
pub const SCHEMA_COLUMN_BOUND: usize = 32;
/// **At most 32 queries a file.**
pub const SCHEMA_QUERY_BOUND: usize = 32;
/// **At most 32 appends a file.**
pub const SCHEMA_APPEND_BOUND: usize = 32;

/// The most prepared writes a schema file declares.
pub const SCHEMA_WRITE_BOUND: usize = 32;
/// **At most 32 rules a file** (`state-management-spec-16` TF-BOUND).
pub const SCHEMA_RULE_BOUND: usize = 32;
/// **At most 8 conditions a rule** (`state-management-spec-16` TF-BOUND).
pub const RULE_MATCH_BOUND: usize = 8;
/// **A query's statement, 1 to 8192 bytes.**
pub const SCHEMA_SQL_BOUND: usize = 8_192;
/// **`[election]` renders in at most 8192 bytes**, its compact JSON as the
/// enter carries it (`weaver-types-Spec` section 2.1): the election rides
/// every serving and `Seeding` enter under the 64 KiB envelope, and a laid
/// schema is never replaced, so the bound is judged at the lay. The table is
/// measured as its own two members, and where the file lays a rule the
/// rendering with `carried` resolved from the rules stays within the bound
/// too (`state-management-spec-16` TF-CARRY).
pub const SCHEMA_ELECTION_BOUND: usize = 8_192;

/// **The trace's vocabulary as the floor holds it**, the forty-six spellings
/// of `weaver-trace-Spec` section 3, in that section's order
/// (`weaver-types-Spec` section 2.1). A rule's `kind` is judged against it at
/// the parse, and Weaver Web checks a rule against it before it lays one. The
/// floor links no trace crate, so a test in `weaver-coordinator`, which links
/// both, pins the list to the trace's kinds.
pub const TRACE_KINDS: [&str; 46] = [
    "load",
    "unload",
    "session.closed",
    "turn.started",
    "turn.closed",
    "flush",
    "elision",
    "refusal",
    "message.system",
    "message.user",
    "message.assistant",
    "message.tool_result",
    "tool.call.started",
    "tool.call.completed",
    "fault",
    "model.request",
    "model.output",
    "model.field",
    "model.measurement",
    "model.context",
    "classify.request",
    "classify.output",
    "recall",
    "message.restored",
    "score",
    "save_point",
    "model.unrecovered_call",
    "loop.ask",
    "state.write",
    "admin.act",
    "turn.path",
    "match",
    "state.clear",
    "state.append",
    "conversation.set",
    "state.filtered",
    "state.change",
    "state.remove",
    "reply.ended",
    "replay.fed",
    "replay.changed",
    "tool.files",
    "consult.request",
    "consult.output",
    "fork.opened",
    "fork.closed",
];

/// **The envelope's members a copy may name**, the five the tee carries on
/// every distillate. A copy naming one names no payload path.
pub(crate) const RULE_ENVELOPE_PATHS: [&str; 5] = [
    "envelope.session",
    "envelope.run",
    "envelope.turn",
    "envelope.kind",
    "envelope.sequence",
];

/// **The names a declared table never takes**, per `weaver-types-Spec`
/// section 2.1: the store's own tables and indexes, the engine's table-valued
/// functions a named query may read, and the cutover engine's catalog
/// (state-content/1 and state-content/2), reserved before the cutover lands
/// because nothing migrates, and `file`, which the member's
/// `schema-refused: file` names, so that refusal names the file alone. The
/// prefixes `sqlite_` and `field_elected_` are [`RESERVED_TABLE_PREFIXES`].
pub const RESERVED_TABLE_NAMES: &[&str] = &[
    // the store's tables
    "event",
    "field",
    "message",
    "part",
    "measurement",
    "series",
    "turn",
    // the store's indexes, in the tables' namespace
    "event_run_turn",
    "event_kind_sequence",
    "part_event",
    "series_event",
    // the table-valued functions a query may read
    "json_each",
    "json_tree",
    // the name the member's refusal of the file itself takes
    "file",
    // state-content/1's tables
    "store_meta",
    "content_block",
    "statement_binding",
    "binding_noun",
    "pair_event",
    "tool_pair",
    "span",
    "span_prefix",
    "span_member",
    "observation_run",
    "operation_observation",
    "plan_revision",
    "plan_category",
    "plan_group",
    "plan_step",
    "plan_group_step",
    // state-content/1's indexes
    "binding_verb",
    "binding_condition",
    "noun_value",
    "pair_statement",
    "pair_open",
    "span_open_root",
    "span_open_child",
    "span_task_prompt",
    "span_parent",
    "plan_one_unfinished",
    "plan_one_active",
    // state-content/2's tables
    "governing_version",
    "governing_current",
];

/// **One column of a fixed shape**: its name, type and `required` flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedColumn {
    pub name: &'static str,
    pub column_type: ColumnType,
    pub required: bool,
}

/// **One of the nine tables' fixed shape**: its name, its key's columns in the
/// order the table names them, and its columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedTable {
    pub name: &'static str,
    pub key: &'static [&'static str],
    pub column: &'static [FixedColumn],
}

const fn col(name: &'static str, column_type: ColumnType, required: bool) -> FixedColumn {
    FixedColumn {
        name,
        column_type,
        required,
    }
}

const TEXT: ColumnType = ColumnType::Text;
const INTEGER: ColumnType = ColumnType::Integer;
const BOOLEAN: ColumnType = ColumnType::Boolean;
const JSON: ColumnType = ColumnType::Json;

const BEHAVIOUR_COLUMNS: &[FixedColumn] = &[
    col("verb", TEXT, true),
    col("noun_kind", TEXT, true),
    col("action_kind", TEXT, true),
    col("action", TEXT, false),
    col("receives", TEXT, true),
    col("window", INTEGER, false),
    col("saves", TEXT, false),
    col("side_effects", JSON, true),
    col("chains_to", JSON, true),
];

/// **The nine tables have one shape in every agent**, per `weaver-types-Spec`
/// section 2.1, on the operator's rulings of 2026-12-16
/// (`state-management-spec-15` VB-TABLES): the eight vocabulary tables, then
/// `routes`. A file that declares one of them declares exactly this shape.
/// **`queries` stands beside the nine**, on the operator's approval of
/// 2026-12-28 (`state-management-spec-15` VB-QUERIES): one shape too, declared
/// or not whatever else is, and last here, since it follows the nine wherever
/// they are named in order.
pub const FIXED_TABLES: &[FixedTable] = &[
    FixedTable {
        name: "vocabulary",
        key: &["word", "part"],
        column: &[
            col("word", TEXT, true),
            col("part", TEXT, true),
            col("forms", JSON, false),
            col("sense", TEXT, false),
            col("kind", TEXT, false),
            col("rule_id", TEXT, false),
            col("disposition", TEXT, false),
            col("scheme", TEXT, false),
        ],
    },
    FixedTable {
        name: "gate_input",
        key: &["verb", "noun_kind"],
        column: BEHAVIOUR_COLUMNS,
    },
    FixedTable {
        name: "state_output",
        key: &["verb", "noun_kind"],
        column: BEHAVIOUR_COLUMNS,
    },
    FixedTable {
        name: "model_output",
        key: &["verb", "noun_kind"],
        column: BEHAVIOUR_COLUMNS,
    },
    FixedTable {
        name: "supervisory",
        key: &["id"],
        column: &[
            col("id", TEXT, true),
            col("conditions", JSON, true),
            col("action_kind", TEXT, true),
            col("action", TEXT, false),
            col("receives", TEXT, true),
            col("saves", TEXT, false),
            col("side_effects", JSON, true),
            col("approved_by", TEXT, true),
            col("approved_at", TEXT, true),
        ],
    },
    FixedTable {
        name: "risky_words",
        key: &["word", "risky_verb"],
        column: &[
            col("word", TEXT, true),
            col("risky_verb", TEXT, true),
            col("source", TEXT, true),
        ],
    },
    FixedTable {
        name: "tools",
        key: &["name"],
        column: &[
            col("name", TEXT, true),
            col("script", TEXT, true),
            col("sha256", TEXT, true),
            col("side_effects", JSON, true),
            col("placement", TEXT, true),
            col("translate_returns", BOOLEAN, true),
            col("timeout_ms", INTEGER, true),
            col("approved_by", TEXT, true),
            col("approved_at", TEXT, true),
        ],
    },
    FixedTable {
        name: "settings",
        key: &["name"],
        column: &[col("name", TEXT, true), col("value", INTEGER, true)],
    },
    FixedTable {
        name: "routes",
        key: &["position"],
        column: &[
            col("position", INTEGER, true),
            col("caller_kind", TEXT, true),
            col("caller", INTEGER, true),
            col("loop", TEXT, true),
            col("approved_by", TEXT, true),
            col("approved_at", TEXT, true),
        ],
    },
    FixedTable {
        name: QUERIES_TABLE,
        key: &["name"],
        column: &[
            col("name", TEXT, true),
            col("purpose", TEXT, true),
            col("words", JSON, true),
            col("statement", TEXT, true),
            col("parameters", JSON, true),
            col("most_rows", INTEGER, true),
            col("sql", TEXT, true),
            col("translate_returns", BOOLEAN, true),
            col("frame", TEXT, false),
            col("approved_by", TEXT, true),
            col("approved_at", TEXT, true),
        ],
    },
];

/// **The table of queries held as rows** (`state-management-spec-15`
/// VB-QUERIES).
pub const QUERIES_TABLE: &str = "queries";

/// **At most 64 rows in `queries`**, so the load event that names each one
/// with its digest stays small.
pub const QUERIES_BOUND: usize = 64;

/// **The bound on a row's `frame`**, 1024 bytes of its JSON spelling, the
/// quotes excluded (VB-QUERIES): an answer carries it beside the rows, and any
/// one row of a table still fits the answer's bound
/// (`weaver-coordinator-loop-contract` section 2.2).
pub const QUERY_FRAME_BOUND: usize = 1024;

/// **The eight vocabulary tables**, which stand together or not at all: every
/// fixed table but `routes` and `queries`.
pub fn vocabulary_tables() -> impl Iterator<Item = &'static FixedTable> {
    FIXED_TABLES
        .iter()
        .filter(|table| table.name != "routes" && table.name != QUERIES_TABLE)
}

/// **The fixed shape a table of this name must have**, if it is one of the
/// nine or `queries`.
pub fn fixed_table(name: &str) -> Option<&'static FixedTable> {
    FIXED_TABLES.iter().find(|table| table.name == name)
}

/// **At most 8 laid loops an agent**, `LOOPS_LAID`
/// (`weaver-coordinator-loop-contract` section 2.5), the laid loops' own
/// ([`crate::laid_loop`]), so the two grammars are one.
pub const LOOPS_LAID: usize = crate::laid_loop::LOOPS_LAID;

/// **A loop's decode cap**, 1 to 63, 8 where its install states none
/// (`weaver-admin-operator-contract` section 8.9, version 10), the laid
/// loops' own.
pub const MAX_DECODES: std::ops::RangeInclusive<u8> = 1..=crate::laid_loop::DECODES_MAX;

/// The cap where an install states none, the laid loops' own.
pub const MAX_DECODES_DEFAULT: u8 = crate::laid_loop::DECODES_DEFAULT;

/// **A loop's name** (`weaver-coordinator-loop-contract` section 2.5), which a
/// route's `loop` is judged by at the laying (`state-management-spec-15`
/// VB-ROUTE): the laid loops' own grammar, 1 to 64 bytes of `a` to `z`, `0`
/// to `9` and `-`, other than `wires`, so a route never names a loop no
/// install can lay.
pub fn loop_name_admitted(name: &str) -> bool {
    crate::laid_loop::name_admitted(name)
}

/// **An approval's `approved_by`**, 1 to 255 printable ASCII bytes, for
/// `routes`, `supervisory` and `tools` alike, on the planning seat's
/// acceptance of 2026-12-16 (`state-management-spec-15` sections 1, 4 and 7).
pub fn approved_by_admitted(by: &str) -> bool {
    origin_admitted(by)
}

/// **An approval's `approved_at`**: RFC 3339 in UTC with `Z` and whole
/// seconds, `YYYY-MM-DDTHH:MM:SSZ`, exactly 20 bytes, a real calendar time.
pub fn approved_at_admitted(at: &str) -> bool {
    let b = at.as_bytes();
    if b.len() != 20 {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &b[range];
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    let shape = b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z';
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        digits(0..4),
        digits(5..7),
        digits(8..10),
        digits(11..13),
        digits(14..16),
        digits(17..19),
    ) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    shape && (1..=days).contains(&day) && hour < 24 && minute < 60 && second < 60
}

/// **The prefixes a declared table's name never begins with**: the engine's
/// `sqlite_`, and `field_elected_`, the election's indexes.
pub const RESERVED_TABLE_PREFIXES: &[&str] = &["sqlite_", "field_elected_"];

/// **A name is an identifier**, `[a-z][a-z0-9_]{0,62}`, per
/// `weaver-types-Spec` section 2.1: every table, column, query, append, rule
/// and parameter name.
pub fn is_identifier(name: &str) -> bool {
    let bytes = name.as_bytes();
    matches!(bytes.first(), Some(b'a'..=b'z'))
        && bytes.len() <= 63
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// A query's statement is 1 to [`SCHEMA_SQL_BOUND`] bytes and holds no control
/// character but tab, line feed and carriage return, the prompt's rule (Unicode category Cc).
pub(in crate::config) fn statement_admitted(sql: &str) -> bool {
    (1..=SCHEMA_SQL_BOUND).contains(&sql.len()) && sql.chars().all(crate::wire::prompt_admits)
}

/// **Whether a table may take `name`**: an identifier, not reserved.
pub fn table_name_admitted(name: &str) -> bool {
    is_identifier(name) && !name_reserved(name)
}

/// Whether the store holds `name` for itself: a reserved name, or one
/// beginning with a reserved prefix.
pub(super) fn name_reserved(name: &str) -> bool {
    RESERVED_TABLE_NAMES.contains(&name)
        || RESERVED_TABLE_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// **What an Install state entry's key is to a laid schema**, on the
/// operator's ruling of 2026-12-14 that a table too large for one entry
/// crosses as parts (`weaver-admin-Spec` section 4, step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePart<'a> {
    /// The key names no declared table and is no part of one: it lands as
    /// any keyed entry does.
    None,
    /// Part `number` of the declared table `table`: 1 for the key that is
    /// the table's name, N for its name, a `.` and N.
    Part { table: &'a str, number: u32 },
    /// A declared table's name, a `.` and digits that are no part's number:
    /// `0`, `1`, one with a leading zero, or one past `u32`. Admin refuses it.
    Malformed { table: &'a str },
}

/// **Read `key` against the declared tables `declared` names**: the table's
/// own name is its first part, and its name, a `.` and a number from `2`, in
/// decimal with no leading zero, a further part. A table's name is an
/// identifier and holds no `.`, so no key is both a table's name and a part.
pub fn table_part<'a>(key: &'a str, declared: impl Fn(&str) -> bool) -> TablePart<'a> {
    if declared(key) {
        return TablePart::Part {
            table: key,
            number: 1,
        };
    }
    let Some((table, digits)) = key.rsplit_once('.') else {
        return TablePart::None;
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || !declared(table) {
        return TablePart::None;
    }
    match digits.parse::<u32>() {
        Ok(number) if number >= 2 && !digits.starts_with('0') => TablePart::Part { table, number },
        _ => TablePart::Malformed { table },
    }
}

/// **A part's rows, and the count a split table's first part states**, on the
/// operator's pick of 2026-12-15 that a split table's parts carry their count
/// (`weaver-admin-Spec` section 4, step 2). A value spelled as an object is
/// exactly `parts` and `rows`: `parts` the count, a non-negative integer, and
/// `rows` the part's rows as written. Any other value is the rows themselves,
/// stating no count. Whether a count may stand, and what it must be, is the
/// caller's to judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartSpelling<'a> {
    /// The count the part states, or `None` where it is the rows alone.
    pub parts: Option<u64>,
    /// The rows' spelling, as written.
    pub rows: &'a str,
}

/// **Read a part's value as [`PartSpelling`]**: an object is exactly `parts`
/// then or after `rows`, each once, and anything else in it is refused, so a
/// counted part is never read as rows. A value that is no object is its rows.
pub fn part_spelling(spelling: &str) -> Result<PartSpelling<'_>, String> {
    if !spelling.trim_start().starts_with('{') {
        return Ok(PartSpelling {
            parts: None,
            rows: spelling,
        });
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Counted<'a> {
        parts: u64,
        #[serde(borrow)]
        rows: &'a serde_json::value::RawValue,
    }
    let counted: Counted<'_> = serde_json::from_str(spelling).map_err(|_| {
        "it is neither an array of rows nor an object of exactly `parts`, a count, and `rows`"
            .to_string()
    })?;
    Ok(PartSpelling {
        parts: Some(counted.parts),
        rows: counted.rows.get(),
    })
}

/// **`[state-schema]`'s three rules**, per `weaver-types-Spec` section 2.1:
/// `sha256` 64 lowercase hex, `version` 1 to 2^63 - 1, `origin` 1 to 255
/// printable ASCII bytes. The lay's frame holds the same three.
pub fn sha256_admitted(sha256: &str) -> bool {
    sha256.len() == 64
        && sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `version`'s rule, the largest TOML integer its top.
pub fn schema_version_admitted(version: u64) -> bool {
    (1..=i64::MAX as u64).contains(&version)
}

/// `origin`'s rule.
pub fn origin_admitted(origin: &str) -> bool {
    (1..=255).contains(&origin.len()) && origin.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

#[cfg(feature = "config")]
pub use parse::{fixed_tables_refusal, parse_schema};

#[cfg(feature = "config")]
pub(super) use parse::check_state_schema;

#[cfg(feature = "config")]
mod parse;

#[cfg(feature = "config")]
mod rule;

#[cfg(all(test, feature = "config"))]
mod tests;
