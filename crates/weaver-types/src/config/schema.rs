//! **The agent's declared schema**, per `weaver-types-Spec` section 2.1, on the
//! operator's rulings of 2026-12-11: `schema.toml`, written by Weaver Web and
//! laid by admin into the agent's territory, holding the declared tables, the
//! tee's election and the named queries. The declaration binds it by digest in
//! `[state-schema]` ([`StateSchema`]).
//!
//! The parse judges the grammar, the bounds and the names. What needs an
//! engine, a query's proof, is the state member's at open (`weaver-state-Spec`
//! section 3), since admin links no engine.

use serde::{Deserialize, Serialize};

use super::StateElection;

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
}

/// **A declared table**: a name, an `about`, one key and 1 to 32 columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DeclaredTable {
    pub name: String,
    pub about: Option<String>,
    /// The one column that keys the table, a required column of it.
    pub key: String,
    pub column: Vec<DeclaredColumn>,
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
/// **A query's statement, 1 to 8192 bytes.**
pub const SCHEMA_SQL_BOUND: usize = 8_192;
/// **`[election]` renders in at most 8192 bytes**, its compact JSON as the
/// enter carries it (`weaver-types-Spec` section 2.1): the election rides
/// every serving and `Seeding` enter under the 64 KiB envelope, and a laid
/// schema is never replaced, so the bound is judged at the lay.
pub const SCHEMA_ELECTION_BOUND: usize = 8_192;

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

/// **The prefixes a declared table's name never begins with**: the engine's
/// `sqlite_`, and `field_elected_`, the election's indexes.
pub const RESERVED_TABLE_PREFIXES: &[&str] = &["sqlite_", "field_elected_"];

/// **A name is an identifier**, `[a-z][a-z0-9_]{0,62}`, per
/// `weaver-types-Spec` section 2.1: every table, column, query and parameter
/// name.
pub fn is_identifier(name: &str) -> bool {
    let bytes = name.as_bytes();
    matches!(bytes.first(), Some(b'a'..=b'z'))
        && bytes.len() <= 63
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// **Whether a table may take `name`**: an identifier, not reserved.
pub fn table_name_admitted(name: &str) -> bool {
    is_identifier(name)
        && !RESERVED_TABLE_NAMES.contains(&name)
        && !RESERVED_TABLE_PREFIXES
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
pub use parse::parse_schema;

#[cfg(feature = "config")]
pub(super) use parse::check_state_schema;

#[cfg(feature = "config")]
mod parse;

#[cfg(all(test, feature = "config"))]
mod tests;
