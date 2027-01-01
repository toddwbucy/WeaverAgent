//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! **The schema file** (Spec 6.4; WeaverAgent's `weaver-types-Spec`
//! section 2.1, held beside this module as read, `schema-file-cd6dc8fc.md`):
//! `schema.toml`, the tables with their search indexes and what a running
//! agent may do to each, the election, the named queries, the named appends,
//! the prepared writes and the trace filter rules an agent's state stands
//! under. Weaver Web writes the file, keeps every version of
//! it, and hands its bytes over at the move; admin lays it and the state member
//! stands it. **No canonical form**: the file is its bytes as written, and
//! its digest is the SHA-256 of those bytes, so nothing here reformats it.
//!
//! [`parse`] judges what the agent's parse judges, with the same words
//! (`Malformed`, `UnknownField`, `MissingField`, `BadValue`) and the same
//! field paths (`table.<n>.column.<m>.type`), so a file this server accepts
//! is one admin accepts at the lay. What needs an engine, each named query
//! prepared under the state member's authorizer, is [`prove`]'s, behind the
//! `schema` feature.
//!
//! This crate links no crate of the agent (Spec 1). The passage is held as
//! read, and a test fails where the reserved names, the bounds, the fixed
//! tables' shapes, a rule's kinds or template 1 here and in the copy differ.

pub mod access;
pub mod fixed;
pub mod fixed_rows;
pub mod row;
pub mod rule;
pub mod search;
pub mod write;

use serde_json::{Map, Value};
use toml::Value as Toml;

/// **The WeaverAgent commit the schema file's grammar was read at.**
pub const SCHEMA_FILE_READ_AT: &str = "cd6dc8fc0d4b0e02504a6cfc3cb2b915f60d4114";

/// The most bytes a schema file holds.
pub const FILE_BOUND: usize = 65_536;
/// The most tables a file declares, columns a table, queries a file and
/// appends a file.
pub const TABLES_BOUND: usize = 32;
pub const COLUMNS_BOUND: usize = 32;
pub const QUERIES_BOUND: usize = 32;
pub const APPENDS_BOUND: usize = 32;
/// The most bytes one query's statement holds.
pub const SQL_BOUND: usize = 8_192;
/// **The most bytes the election's rendering holds**, the compact JSON the
/// enter carries (`SCHEMA_ELECTION_BOUND`): the election rides every serving
/// and `Seeding` enter under the agent's envelope, and a laid schema is
/// never replaced, so the bound is judged before the file is laid.
pub const ELECTION_BOUND: usize = 8_192;
/// The most bytes a table's Install state entry holds, spelled: admin's
/// bound, shown here and judged on the rows (Spec 6.4).
pub const ENTRY_BOUND: usize = 61_440;

/// **The names no table takes**, each with why: the store's own tables and
/// indexes, the table-valued functions a query may read, and the cutover
/// engine's catalog (state-content/1 and /2). A name beginning `sqlite_` or
/// `field_elected_` is refused besides.
pub const RESERVED: [&str; 43] = [
    // The store's tables and indexes.
    "event",
    "field",
    "message",
    "part",
    "measurement",
    "series",
    "turn",
    "event_run_turn",
    "event_kind_sequence",
    "part_event",
    "series_event",
    // The table-valued functions a query may read.
    "json_each",
    "json_tree",
    // The name the agent's refusal of the file itself takes.
    "file",
    // state-content/1's tables.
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
    // state-content/1's indexes.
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
    // state-content/2's tables.
    "governing_version",
    "governing_current",
];

/// **The reserved names ahead of the copy read**: a name the agent reserves
/// before the passage read at [`SCHEMA_FILE_READ_AT`] carries it, refused
/// here at once. Its test fails once the copy carries the name, so the name
/// is taken off this list when the copy moves. None stands today: `file`,
/// the last, is in the copy.
pub const RESERVED_AHEAD_OF_THE_COPY: [&str; 0] = [];

/// The prefixes no table name takes: the engine's, and the election's
/// indexes.
pub const RESERVED_PREFIXES: [&str; 2] = ["sqlite_", "field_elected_"];

/// **Template 1**, as the agent's Spec writes it in full: one table,
/// `entries`, keyed by `key`, a required `json` value, the election
/// `create-agent.sh` writes, and the query `entry`. Today's Prepare entries
/// are its rows (Spec 6.4).
pub const TEMPLATE_1: &str = r#"about = "Template 1: one entries table, a value under each key."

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
"#;

/// **Template 1's second version**: template 1 and the `routes` table in
/// its fixed shape, each column said, since every laid schema declares
/// `routes` and the lay refuses a file without it. Made by migration
/// `0077`, its text this byte for byte, which a test holds. Template 1's
/// first version stays as the agent's Spec writes it, to be read and based
/// on, and a new agent starts from this one.
pub const TEMPLATE_1_V2: &str = r#"about = "Template 1: one entries table, a value under each key, and the routes every laid schema declares."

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

[[table]]
name = "routes"
about = "Which laid loop serves each caller. The rules are read in position order, and the first match wins."
key = "position"

[[table.column]]
name = "position"
type = "integer"
required = true
about = "The rule's place: unique, and read in ascending order."

[[table.column]]
name = "caller_kind"
type = "text"
required = true
about = "uid or group."

[[table.column]]
name = "caller"
type = "integer"
required = true
about = "The caller's uid, or the gid of a group it holds."

[[table.column]]
name = "loop"
type = "text"
required = true
about = "The laid loop that serves the caller."

[[table.column]]
name = "approved_by"
type = "text"
required = true
about = "The person who approved the rule, by their identity."

[[table.column]]
name = "approved_at"
type = "text"
required = true
about = "When they approved it, UTC to the second."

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
"#;

/// **The word a refusal carries**, the agent's `ConfigError` variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Malformed,
    UnknownField,
    MissingField,
    BadValue,
}

impl Word {
    pub fn as_str(self) -> &'static str {
        match self {
            Word::Malformed => "Malformed",
            Word::UnknownField => "UnknownField",
            Word::MissingField => "MissingField",
            Word::BadValue => "BadValue",
        }
    }
}

/// **Why a file is refused**: the word, the field it names (empty for the
/// whole file) and a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub word: Word,
    pub field: String,
    pub why: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.field.is_empty() {
            write!(f, "{}: {}", self.word.as_str(), self.why)
        } else {
            write!(f, "{} at {}: {}", self.word.as_str(), self.field, self.why)
        }
    }
}

fn refused(word: Word, field: impl Into<String>, why: impl Into<String>) -> Refused {
    Refused {
        word,
        field: field.into(),
        why: why.into(),
    }
}

/// A column's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    Text,
    Integer,
    Boolean,
    Json,
}

impl ColumnType {
    pub fn as_str(self) -> &'static str {
        match self {
            ColumnType::Text => "text",
            ColumnType::Integer => "integer",
            ColumnType::Boolean => "boolean",
            ColumnType::Json => "json",
        }
    }

    pub fn parse(text: &str) -> Option<ColumnType> {
        Some(match text {
            "text" => ColumnType::Text,
            "integer" => ColumnType::Integer,
            "boolean" => ColumnType::Boolean,
            "json" => ColumnType::Json,
            _ => return None,
        })
    }
}

/// A named query's parameter type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    Text,
    Integer,
    Boolean,
}

impl ParameterType {
    pub fn as_str(self) -> &'static str {
        match self {
            ParameterType::Text => "text",
            ParameterType::Integer => "integer",
            ParameterType::Boolean => "boolean",
        }
    }

    pub fn parse(text: &str) -> Option<ParameterType> {
        Some(match text {
            "text" => ParameterType::Text,
            "integer" => ParameterType::Integer,
            "boolean" => ParameterType::Boolean,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub column_type: ColumnType,
    pub required: bool,
    pub about: Option<String>,
}

/// **A table's key**: one column's name, or two in the order written
/// (`key = ["verb", "noun_kind"]`). Each is a required column of the table,
/// named once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableKey {
    One(String),
    Two([String; 2]),
}

impl TableKey {
    /// The key's columns, in order.
    pub fn columns(&self) -> &[String] {
        match self {
            TableKey::One(name) => std::slice::from_ref(name),
            TableKey::Two(names) => names,
        }
    }

    /// Whether `name` is one of the key's columns.
    pub fn holds(&self, name: &str) -> bool {
        self.columns().iter().any(|c| c == name)
    }

    /// The key's one column, where it has one.
    pub fn one(&self) -> Option<&str> {
        match self {
            TableKey::One(name) => Some(name),
            TableKey::Two(_) => None,
        }
    }
}

/// **The key as a sentence names it**: one column's name, or the two
/// joined by "and" in the key's order.
impl std::fmt::Display for TableKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TableKey::One(name) => f.write_str(name),
            TableKey::Two([a, b]) => write!(f, "{a} and {b}"),
        }
    }
}

impl From<&str> for TableKey {
    fn from(name: &str) -> TableKey {
        TableKey::One(name.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub name: String,
    pub about: Option<String>,
    pub key: TableKey,
    pub columns: Vec<Column>,
    /// The search index the table carries, if any ([`search`]).
    pub search: Option<search::Search>,
    /// What a running agent may do to the table, as the file states it; read
    /// through [`SchemaFile::access`].
    pub access: Option<access::Access>,
}

impl Table {
    /// Whether `name` is the table's, or its search index's: the two stand
    /// in one namespace.
    fn holds_name(&self, name: &str) -> bool {
        self.name == name || self.search.as_ref().is_some_and(|s| s.name == name)
    }

    /// The column of `name`, where the table has one.
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub parameter_type: ParameterType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub name: String,
    pub about: Option<String>,
    pub sql: String,
    pub parameters: Vec<Parameter>,
    /// **Whether the answer is put into STE before a lookup reads it**,
    /// where a behaviour row runs the query as its action; `false` where
    /// the file does not state it. The parse judges a boolean and nothing
    /// more, and the file spells it `translate-returns`, its keys being
    /// kebab-case.
    pub translate_returns: bool,
}

/// **What an append binds to a column**: the action's received text, the
/// matched noun, the turn's identity, the UTC time of the append, or the
/// origin the harness computes. Each is a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendInput {
    Received,
    Noun,
    Turn,
    Time,
    Origin,
}

impl AppendInput {
    pub const ALL: [AppendInput; 5] = [
        AppendInput::Received,
        AppendInput::Noun,
        AppendInput::Turn,
        AppendInput::Time,
        AppendInput::Origin,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AppendInput::Received => "received",
            AppendInput::Noun => "noun",
            AppendInput::Turn => "turn",
            AppendInput::Time => "time",
            AppendInput::Origin => "origin",
        }
    }

    pub fn parse(text: &str) -> Option<AppendInput> {
        AppendInput::ALL.into_iter().find(|i| i.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub column: String,
    pub input: AppendInput,
}

/// **A named append**: a declared table and the input each of its bound
/// columns takes. No statement: the member builds the one `INSERT` from
/// the bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Append {
    pub name: String,
    pub about: Option<String>,
    pub table: String,
    pub binding: Vec<Binding>,
}

/// **A schema file, judged**: its parts as written. The election is the
/// declaration screen's type ([`crate::declaration::state_election`]),
/// since its grammar is `[state-election]`'s unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaFile {
    pub about: Option<String>,
    pub tables: Vec<Table>,
    pub election: Option<crate::declaration::state_election::StateElection>,
    pub queries: Vec<Query>,
    pub appends: Vec<Append>,
    /// The prepared writes ([`access`]).
    pub writes: Vec<access::Write>,
    /// The trace filter rules ([`rule`]).
    pub rules: Vec<rule::Rule>,
}

impl SchemaFile {
    /// The table of `name`, where the file declares one.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// **Whether the file declares `routes`**, which every laid schema
    /// does: the parse reads a file without it, and the lay refuses it.
    pub fn declares_routes(&self) -> bool {
        self.table(fixed::ROUTES).is_some()
    }

    /// Whether some named append names the table `name`.
    pub fn appended(&self, name: &str) -> bool {
        self.appends.iter().any(|a| a.table == name)
    }

    /// **Whether some rule fills the table `name`**, whose rows are the
    /// rules' alone: Install state leaves it out, empty or not, since the
    /// agent refuses any entry of it.
    pub fn ruled(&self, name: &str) -> bool {
        self.rules.iter().any(|r| r.table == name)
    }
}

/// **Whether `name` is an identifier**: a lowercase ASCII letter, then at
/// most 62 lowercase ASCII letters, digits or underscores.
pub fn is_identifier(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 63
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// **Whether a table may take `name`**: none the store, the engine, the
/// election or the cutover's catalog holds.
pub fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name) || RESERVED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// **The rules a parse judges by.** Today's are the agent's as read, which
/// every new write and every lay meets. A version saved before them is read
/// by the rules of its day: the checks added at [`SCHEMA_FILE_READ_AT`] that
/// refuse what an older rule took (the name `turn`, the fixed tables'
/// shapes, the eight together, the election's rendering bound) are left
/// out, so a saved version still loads, shows, and can be based on or
/// discarded, and what today's rules refuse meets them, with its sentence,
/// at any new save or lay made from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rules {
    Today,
    OfItsDay,
}

/// **The file judged by today's rules**, or the first refusal, in the
/// agent's order: the bound and the encoding, then the grammar, then each
/// list in turn. Every new write and every lay is judged here.
pub fn parse(source: &[u8]) -> Result<SchemaFile, Refused> {
    parse_by(source, Rules::Today)
}

/// **A saved version read by the rules of its day** ([`Rules`]): for every
/// reader of a version already stored, never for a write.
pub fn parse_saved(source: &[u8]) -> Result<SchemaFile, Refused> {
    parse_by(source, Rules::OfItsDay)
}

/// Whether `name` was reserved after a file could have been saved with it:
/// `turn`, which the store took on 2026-12-16.
fn reserved_since_saved(name: &str) -> bool {
    name == "turn"
}

fn parse_by(source: &[u8], rules: Rules) -> Result<SchemaFile, Refused> {
    if source.len() > FILE_BOUND {
        return Err(refused(
            Word::Malformed,
            "",
            format!("a schema file is at most {FILE_BOUND} bytes"),
        ));
    }
    let text = std::str::from_utf8(source)
        .map_err(|_| refused(Word::Malformed, "", "a schema file is UTF-8"))?;
    let top: toml::Table = toml::from_str(text)
        .map_err(|e| refused(Word::Malformed, "", format!("not TOML: {}", e.message())))?;
    only(
        &top,
        "",
        &[
            "about", "table", "election", "query", "append", "write", "rule",
        ],
    )?;
    let about = about_of(&top, "about")?;

    let mut tables: Vec<Table> = Vec::new();
    let table_list = list(&top, "table")?;
    if table_list.len() > TABLES_BOUND {
        return Err(refused(
            Word::BadValue,
            "table",
            format!("a schema file declares at most {TABLES_BOUND} tables"),
        ));
    }
    all_tables(table_list, "table")?;
    for (n, value) in table_list.iter().enumerate() {
        let at = format!("table.{n}");
        let table = table_of(value, &at, rules, &|name| {
            tables.iter().any(|t| t.holds_name(name))
        })?;
        if rules == Rules::Today {
            fixed::judge(&table, &at)?;
        }
        tables.push(table);
    }
    search::judge_shadows(&tables)?;
    if rules == Rules::Today {
        fixed::judge_together(&tables)?;
    }

    let election = match top.get("election") {
        None => None,
        Some(value) => Some(election_of(value, rules)?),
    };

    let mut queries: Vec<Query> = Vec::new();
    let query_list = list(&top, "query")?;
    if query_list.len() > QUERIES_BOUND {
        return Err(refused(
            Word::BadValue,
            "query",
            format!("a schema file declares at most {QUERIES_BOUND} queries"),
        ));
    }
    all_tables(query_list, "query")?;
    for (n, value) in query_list.iter().enumerate() {
        let at = format!("query.{n}");
        let query = query_of(value, &at, &|name| queries.iter().any(|q| q.name == name))?;
        queries.push(query);
    }

    let mut appends: Vec<Append> = Vec::new();
    let append_list = list(&top, "append")?;
    if append_list.len() > APPENDS_BOUND {
        return Err(refused(
            Word::BadValue,
            "append",
            format!("a schema file declares at most {APPENDS_BOUND} appends"),
        ));
    }
    all_tables(append_list, "append")?;
    for (n, value) in append_list.iter().enumerate() {
        let at = format!("append.{n}");
        let append = append_of(value, &at, &tables, &|name| {
            queries.iter().any(|q| q.name == name) || appends.iter().any(|a| a.name == name)
        })?;
        appends.push(append);
    }

    let mut writes: Vec<access::Write> = Vec::new();
    let write_list = list(&top, "write")?;
    if write_list.len() > access::WRITES_BOUND {
        return Err(refused(
            Word::BadValue,
            "write",
            format!(
                "a schema file declares at most {} prepared writes",
                access::WRITES_BOUND
            ),
        ));
    }
    all_tables(write_list, "write")?;
    for (n, value) in write_list.iter().enumerate() {
        let write = access::write_of(value, &format!("write.{n}"), &tables, &|name| {
            queries.iter().any(|q| q.name == name)
                || appends.iter().any(|a| a.name == name)
                || writes.iter().any(|w| w.name == name)
        })?;
        writes.push(write);
    }

    let mut filter: Vec<rule::Rule> = Vec::new();
    for (n, entry) in rule::tables_in(&top, "", "rule", false, rule::RULES_BOUND)?
        .into_iter()
        .enumerate()
    {
        let rule = rule::rule_of(entry, &format!("rule.{n}"), &tables, &appends, &|name| {
            queries.iter().any(|q| q.name == name)
                || appends.iter().any(|a| a.name == name)
                || writes.iter().any(|w| w.name == name)
                || filter.iter().any(|r| r.name == name)
        })?;
        filter.push(rule);
    }
    let file = SchemaFile {
        about,
        tables,
        election,
        queries,
        appends,
        writes,
        rules: filter,
    };
    access::judge(&file)?;
    // **The election with what the rules read stays within its bound**,
    // judged where the file lays a rule and nowhere else, as the agent's is.
    if !file.rules.is_empty() {
        let rendered = carried_rendering(file.election.as_ref(), &file.rules).len();
        if rendered > ELECTION_BOUND {
            return Err(refused(
                Word::BadValue,
                "rule",
                format!(
                    "renders, with the election, at most {ELECTION_BOUND} bytes of the compact JSON the agent's enter carries, and these render {rendered}"
                ),
            ));
        }
    }

    Ok(file)
}

fn join(at: &str, member: &str) -> String {
    if at.is_empty() {
        member.to_owned()
    } else {
        format!("{at}.{member}")
    }
}

/// Every key of `table` one of `allowed`, else `UnknownField` naming it.
fn only(table: &toml::Table, at: &str, allowed: &[&str]) -> Result<(), Refused> {
    match table.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(refused(
            Word::UnknownField,
            join(at, key),
            "is not a member the schema file's grammar holds",
        )),
        None => Ok(()),
    }
}

fn table_at<'a>(value: &'a Toml, at: &str) -> Result<&'a toml::Table, Refused> {
    value
        .as_table()
        .ok_or_else(|| refused(Word::BadValue, at, "is not a table"))
}

/// Every entry of the list at `at` a table, judged before any entry is, as
/// the agent's parse has it.
fn all_tables(items: &[Toml], at: &str) -> Result<(), Refused> {
    for (n, value) in items.iter().enumerate() {
        table_at(value, &format!("{at}.{n}"))?;
    }
    Ok(())
}

/// An optional `about`: a string where present.
fn about_of(table: &toml::Table, at: &str) -> Result<Option<String>, Refused> {
    let key = at.rsplit('.').next().unwrap_or(at);
    match table.get(key) {
        None => Ok(None),
        Some(Toml::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(refused(Word::BadValue, at, "is a string")),
    }
}

/// A list member, the empty list where absent.
fn list<'a>(table: &'a toml::Table, at: &str) -> Result<&'a [Toml], Refused> {
    let key = at.rsplit('.').next().unwrap_or(at);
    match table.get(key) {
        None => Ok(&[]),
        Some(Toml::Array(items)) => Ok(items),
        Some(_) => Err(refused(Word::BadValue, at, "is a list")),
    }
}

fn required_string(table: &toml::Table, at: &str, key: &str) -> Result<String, Refused> {
    match table.get(key) {
        None => Err(refused(Word::MissingField, join(at, key), "is required")),
        Some(Toml::String(s)) => Ok(s.clone()),
        Some(_) => Err(refused(Word::BadValue, join(at, key), "is a string")),
    }
}

fn name_of(table: &toml::Table, at: &str) -> Result<String, Refused> {
    let name = required_string(table, at, "name")?;
    if !is_identifier(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "is a lowercase ASCII letter, then at most 62 lowercase ASCII letters, digits or underscores",
        ));
    }
    Ok(name)
}

fn table_of(
    value: &Toml,
    at: &str,
    rules: Rules,
    taken: &dyn Fn(&str) -> bool,
) -> Result<Table, Refused> {
    let t = table_at(value, at)?;
    only(
        t,
        at,
        &["name", "about", "key", "column", "search", "access"],
    )?;
    let name = name_of(t, at)?;
    if is_reserved(&name) && !(rules == Rules::OfItsDay && reserved_since_saved(&name)) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "is a name the agent's store, its engine or its later catalog holds for itself",
        ));
    }
    if taken(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "names a table or a search index an earlier table names",
        ));
    }
    let about = about_of(t, &join(at, "about"))?;
    let key_at = join(at, "key");
    let key = match t.get("key") {
        None => return Err(refused(Word::MissingField, key_at, "is required")),
        Some(Toml::String(s)) => TableKey::One(s.clone()),
        Some(Toml::Array(items)) => match items.as_slice() {
            [Toml::String(a), Toml::String(b)] => TableKey::Two([a.clone(), b.clone()]),
            _ => {
                return Err(refused(
                    Word::BadValue,
                    key_at,
                    "names one column, or is a list of exactly two column names",
                ));
            }
        },
        Some(_) => {
            return Err(refused(
                Word::BadValue,
                key_at,
                "names one column, or is a list of exactly two column names",
            ));
        }
    };
    let column_at = join(at, "column");
    let column_list = match t.get("column") {
        None => return Err(refused(Word::MissingField, column_at, "is required")),
        Some(Toml::Array(items)) => items,
        Some(_) => return Err(refused(Word::BadValue, column_at, "is a list")),
    };
    if column_list.is_empty() || column_list.len() > COLUMNS_BOUND {
        return Err(refused(
            Word::BadValue,
            column_at,
            format!("a table has 1 to {COLUMNS_BOUND} columns"),
        ));
    }
    let mut columns: Vec<Column> = Vec::new();
    all_tables(column_list, &column_at)?;
    for (m, value) in column_list.iter().enumerate() {
        let at = format!("{column_at}.{m}");
        let c = table_at(value, &at)?;
        only(c, &at, &["name", "type", "required", "about"])?;
        let name = name_of(c, &at)?;
        if columns.iter().any(|x| x.name == name) {
            return Err(refused(
                Word::BadValue,
                join(&at, "name"),
                "names a column an earlier one of the table names",
            ));
        }
        let column_type = match c.get("type") {
            None => {
                return Err(refused(
                    Word::MissingField,
                    join(&at, "type"),
                    "is required",
                ));
            }
            Some(Toml::String(s)) => ColumnType::parse(s).ok_or_else(|| {
                refused(
                    Word::BadValue,
                    join(&at, "type"),
                    "is text, integer, boolean or json",
                )
            })?,
            Some(_) => {
                return Err(refused(
                    Word::BadValue,
                    join(&at, "type"),
                    "is text, integer, boolean or json",
                ));
            }
        };
        let required = match c.get("required") {
            None => {
                return Err(refused(
                    Word::MissingField,
                    join(&at, "required"),
                    "is required: the flag defaults to neither",
                ));
            }
            Some(Toml::Boolean(b)) => *b,
            Some(_) => {
                return Err(refused(
                    Word::BadValue,
                    join(&at, "required"),
                    "is true or false",
                ));
            }
        };
        let about = about_of(c, &join(&at, "about"))?;
        columns.push(Column {
            name,
            column_type,
            required,
            about,
        });
    }
    for (i, name) in key.columns().iter().enumerate() {
        if key.columns()[..i].contains(name) {
            return Err(refused(
                Word::BadValue,
                join(at, "key"),
                "names a column once",
            ));
        }
        match columns.iter().find(|c| &c.name == name) {
            Some(c) if c.required => {}
            _ => {
                return Err(refused(
                    Word::BadValue,
                    join(at, "key"),
                    "names columns of the table whose required is true",
                ));
            }
        }
    }
    let search = match t.get("search") {
        None => None,
        Some(value) => Some(search::search_of(
            value,
            &join(at, "search"),
            &key,
            &columns,
            &|n| n == name || taken(n),
        )?),
    };
    let access = access::access_of(t, at)?;
    Ok(Table {
        name,
        about,
        key,
        columns,
        search,
        access,
    })
}

fn query_of(value: &Toml, at: &str, taken: &dyn Fn(&str) -> bool) -> Result<Query, Refused> {
    let q = table_at(value, at)?;
    only(
        q,
        at,
        &["name", "about", "sql", "parameters", "translate-returns"],
    )?;
    let name = name_of(q, at)?;
    if taken(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "names a query an earlier one names",
        ));
    }
    let about = about_of(q, &join(at, "about"))?;
    let sql = required_string(q, at, "sql")?;
    if sql.is_empty() || sql.len() > SQL_BOUND {
        return Err(refused(
            Word::BadValue,
            join(at, "sql"),
            format!("a query's statement is 1 to {SQL_BOUND} bytes"),
        ));
    }
    if sql
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
    {
        return Err(refused(
            Word::BadValue,
            join(at, "sql"),
            "carries no control character but tab, line feed and carriage return",
        ));
    }
    let parameters_at = join(at, "parameters");
    let mut parameters: Vec<Parameter> = Vec::new();
    let parameter_list = list(q, &parameters_at)?;
    all_tables(parameter_list, &parameters_at)?;
    for (m, value) in parameter_list.iter().enumerate() {
        let at = format!("{parameters_at}.{m}");
        let p = table_at(value, &at)?;
        only(p, &at, &["name", "type"])?;
        let name = name_of(p, &at)?;
        if parameters.iter().any(|x| x.name == name) {
            return Err(refused(
                Word::BadValue,
                join(&at, "name"),
                "names a parameter an earlier one of the query names",
            ));
        }
        let parameter_type = match p.get("type") {
            None => {
                return Err(refused(
                    Word::MissingField,
                    join(&at, "type"),
                    "is required",
                ));
            }
            Some(Toml::String(s)) => ParameterType::parse(s),
            Some(_) => None,
        }
        .ok_or_else(|| {
            refused(
                Word::BadValue,
                join(&at, "type"),
                "is text, integer or boolean",
            )
        })?;
        parameters.push(Parameter {
            name,
            parameter_type,
        });
    }
    let translate_returns = match q.get("translate-returns") {
        None => false,
        Some(Toml::Boolean(b)) => *b,
        Some(_) => {
            return Err(refused(
                Word::BadValue,
                join(at, "translate-returns"),
                "is true or false",
            ));
        }
    };
    Ok(Query {
        name,
        about,
        sql,
        parameters,
        translate_returns,
    })
}

/// **Whether a query's text may stand**, by its length and characters: 1 to
/// [`SQL_BOUND`] bytes, no control character but tab, line feed and carriage
/// return. A query of the file and one held as a row take the same.
pub(crate) fn statement_admitted(sql: &str) -> bool {
    !sql.is_empty()
        && sql.len() <= SQL_BOUND
        && !sql
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
}

/// **A named append**, judged against the file's tables: the table
/// declared and no fixed one; each bound column a `text` column of the
/// table, bound once; the table's required `text` `origin` bound to
/// `origin`; every other required column but the key bound; and the key
/// one `integer` column, which no append binds since the store assigns it.
fn append_of(
    value: &Toml,
    at: &str,
    tables: &[Table],
    taken: &dyn Fn(&str) -> bool,
) -> Result<Append, Refused> {
    // The agent's order (weaver-types `named_append`): the members, the name,
    // the table and its key, then each binding's column before its input,
    // then `origin` and the required columns; each refusal names the member
    // the agent's does.
    let a = table_at(value, at)?;
    only(a, at, &["name", "about", "table", "binding"])?;
    let name = name_of(a, at)?;
    if taken(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "names a query or an append an earlier one names: a behaviour row's action names either",
        ));
    }
    let about = about_of(a, &join(at, "about"))?;
    let table_name = required_string(a, at, "table")?;
    let table_at_ = join(at, "table");
    let Some(table) = tables.iter().find(|t| t.name == table_name) else {
        return Err(refused(
            Word::BadValue,
            table_at_,
            "names a table the file declares",
        ));
    };
    if fixed::shape(&table.name).is_some() {
        return Err(refused(
            Word::BadValue,
            table_at_,
            "names no fixed table: a running agent never changes its own vocabulary, rules, tools, settings, routes or queries",
        ));
    }
    if let Some(search) = &table.search {
        return Err(refused(
            Word::BadValue,
            table_at_,
            format!(
                "names a table with no search index, and {} carries {}",
                table.name, search.name
            ),
        ));
    }
    // The key is one integer column, which the store assigns; so a binding
    // of the key is refused at its column, which is not text.
    let keyed_by_the_store = table
        .key
        .one()
        .and_then(|k| table.column(k))
        .is_some_and(|c| c.column_type == ColumnType::Integer);
    if !keyed_by_the_store {
        return Err(refused(
            Word::BadValue,
            table_at_,
            "names a table keyed by one integer column, since the store assigns it",
        ));
    }
    let binding_at = join(at, "binding");
    let binding_list = match a.get("binding") {
        None => return Err(refused(Word::MissingField, binding_at, "is required")),
        Some(Toml::Array(items)) => items,
        Some(_) => return Err(refused(Word::BadValue, binding_at, "is a list")),
    };
    let mut binding: Vec<Binding> = Vec::new();
    all_tables(binding_list, &binding_at)?;
    for (m, value) in binding_list.iter().enumerate() {
        let at = format!("{binding_at}.{m}");
        let b = table_at(value, &at)?;
        only(b, &at, &["column", "input"])?;
        let column = required_string(b, &at, "column")?;
        let column_at = join(&at, "column");
        match table.column(&column) {
            None => {
                return Err(refused(
                    Word::BadValue,
                    column_at,
                    format!("names a column of the table {}", table.name),
                ));
            }
            Some(c) if c.column_type != ColumnType::Text => {
                return Err(refused(
                    Word::BadValue,
                    column_at,
                    "names a text column: each input is a string",
                ));
            }
            Some(_) => {}
        }
        if binding.iter().any(|x| x.column == column) {
            return Err(refused(
                Word::BadValue,
                column_at,
                "names a column an earlier binding of the append binds",
            ));
        }
        let input = match b.get("input") {
            None => {
                return Err(refused(
                    Word::MissingField,
                    join(&at, "input"),
                    "is required",
                ));
            }
            Some(Toml::String(s)) => AppendInput::parse(s),
            Some(_) => None,
        }
        .ok_or_else(|| {
            refused(
                Word::BadValue,
                join(&at, "input"),
                "is received, noun, turn, time or origin",
            )
        })?;
        binding.push(Binding { column, input });
    }
    let origin_bound = binding
        .iter()
        .any(|b| b.column == "origin" && b.input == AppendInput::Origin);
    match table.column("origin") {
        Some(c) if c.required && c.column_type == ColumnType::Text && origin_bound => {}
        _ => {
            return Err(refused(
                Word::BadValue,
                binding_at,
                "binds the table's required text column origin to the input origin",
            ));
        }
    }
    if let Some(c) = table.columns.iter().find(|c| {
        c.required && !table.key.holds(&c.name) && !binding.iter().any(|b| b.column == c.name)
    }) {
        return Err(refused(
            Word::BadValue,
            binding_at,
            format!(
                "binds every required column but the key, and leaves {} without a value",
                c.name
            ),
        ));
    }
    Ok(Append {
        name,
        about,
        table: table_name,
        binding,
    })
}

/// **`[election]`**, `[state-election]`'s grammar unchanged: judged by the
/// declaration screen's parse, its members' kebab-case read as that parse's
/// names and its refusals named as this file names them.
fn election_of(
    value: &Toml,
    rules: Rules,
) -> Result<crate::declaration::state_election::StateElection, Refused> {
    let t = table_at(value, "election")?;
    only(t, "election", &["all-kinds", "keys"])?;
    let mut map = Map::new();
    for (key, value) in t {
        let json = serde_json::to_value(value)
            .map_err(|e| refused(Word::BadValue, join("election", key), e.to_string()))?;
        map.insert(key.replace('-', "_"), json);
    }
    let election = crate::declaration::state_election::parse(&Value::Object(map)).map_err(|r| {
        let field = r
            .field
            .replacen(crate::declaration::state_election::FIELD, "election", 1)
            .replace("all_kinds", "all-kinds")
            .replace('[', ".")
            .replace(']', "");
        let word = match r.kind {
            crate::declaration::refusal::Kind::Missing => Word::MissingField,
            crate::declaration::refusal::Kind::Unknown => Word::UnknownField,
            _ => Word::BadValue,
        };
        refused(word, field, r.why)
    })?;
    let rendered = election_rendering(&election).len();
    if rules == Rules::Today && rendered > ELECTION_BOUND {
        return Err(refused(
            Word::BadValue,
            "election",
            format!(
                "renders at most {ELECTION_BOUND} bytes of the compact JSON the agent's enter carries, and this one renders {rendered}"
            ),
        ));
    }
    Ok(election)
}

/// **The election's rendering**: the compact JSON the agent's enter
/// carries, `{"all_kinds":..,"keys":[{"kind":..,"paths":[..]}]}`, the
/// record's spelling of the floor's type.
pub fn election_rendering(election: &crate::declaration::state_election::StateElection) -> String {
    election.to_value().to_string()
}

/// **The rendering with the rules' part beside it**, which the enter of an
/// agent laid with a rule carries: the election, the default where the file
/// states none, and `carried` ([`rule::carried`]).
fn carried_rendering(
    election: Option<&crate::declaration::state_election::StateElection>,
    rules: &[rule::Rule],
) -> String {
    let mut value = election
        .cloned()
        .unwrap_or_else(crate::declaration::state_election::StateElection::agents_default)
        .to_value();
    value["carried"] = rule::carried(rules)
        .into_iter()
        .map(|e| serde_json::json!({"kind": e.kind, "paths": e.paths}))
        .collect();
    value.to_string()
}

#[cfg(test)]
pub(crate) mod access_tests;
#[cfg(test)]
pub(crate) mod filter_tests;
#[cfg(test)]
mod tests;
