//! **The fixed tables, one shape in every agent** (Spec 6.4; WeaverAgent's
//! `weaver-types-Spec` section 2.1, held beside this module's parent as
//! read): `vocabulary`, `gate_input`, `state_output`, `model_output`,
//! `supervisory`, `risky_words`, `tools` and `settings`, the eight
//! vocabulary tables, then `routes`, which make the nine, and `queries`
//! beside them. They are ordinary declared tables the
//! harness reads at load. A file that declares one declares it in exactly
//! the shape below: these columns in any order, these types, these
//! `required` flags, and this key, a two-column key in the order shown.
//! Any other column, type, flag or key is refused `BadValue`, naming the
//! table's member that differs.
//!
//! **The eight come together or not at all**, and a file with none of them
//! reads. **`routes` is the lay's, not the parse's**: the parse reads a file
//! without it, so that an agent laid before `routes` can be replaced as a
//! new one, and the lay refuses such a file, naming `routes`
//! ([`super::SchemaFile::declares_routes`]). The values in their rows are
//! the laying's checks, not the parse's. The fixed tables count among the
//! file's 32.
//!
//! **`queries` holds queries as rows**, so an agent that stands can be given
//! one (WeaverAgent's `state-management-spec-15`, VB-QUERIES). It is declared
//! or not whatever else is, and is last in every list of these tables.

use super::{Column, ColumnType, Refused, Table, TableKey, Word, refused};

/// The table of the rules that route a caller to a loop.
pub const ROUTES: &str = "routes";

/// **One fixed table**: its name, its key's columns in order, and each
/// column's name, type and `required` flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub name: &'static str,
    pub key: &'static [&'static str],
    pub columns: &'static [(&'static str, ColumnType, bool)],
}

impl Shape {
    /// **The table this shape declares**, its columns in the shape's order
    /// and no sentences: what a page writes into a file for the person.
    pub fn table(&self) -> Table {
        let key = match self.key {
            [one] => TableKey::One((*one).to_owned()),
            [a, b] => TableKey::Two([(*a).to_owned(), (*b).to_owned()]),
            _ => unreachable!("a fixed key is one column or two"),
        };
        Table {
            name: self.name.to_owned(),
            about: None,
            key,
            columns: self
                .columns
                .iter()
                .map(|(name, column_type, required)| Column {
                    name: (*name).to_owned(),
                    column_type: *column_type,
                    required: *required,
                    about: None,
                })
                .collect(),
            search: None,
            access: None,
        }
    }
}

use ColumnType::{Boolean, Integer, Json, Text};

const BEHAVIOUR: &[(&str, ColumnType, bool)] = &[
    ("verb", Text, true),
    ("noun_kind", Text, true),
    ("action_kind", Text, true),
    ("action", Text, false),
    ("receives", Text, true),
    ("window", Integer, false),
    ("saves", Text, false),
    ("side_effects", Json, true),
    ("chains_to", Json, true),
];

/// The table of the queries held as rows.
pub const QUERIES: &str = "queries";

/// **The fixed shapes**, the eight vocabulary tables first in the passage's
/// order, then `routes`, then `queries`.
pub const FIXED: [Shape; 10] = [
    Shape {
        name: "vocabulary",
        key: &["word", "part"],
        columns: &[
            ("word", Text, true),
            ("part", Text, true),
            ("forms", Json, false),
            ("sense", Text, false),
            ("kind", Text, false),
            ("rule_id", Text, false),
            ("disposition", Text, false),
            ("scheme", Text, false),
        ],
    },
    Shape {
        name: "gate_input",
        key: &["verb", "noun_kind"],
        columns: BEHAVIOUR,
    },
    Shape {
        name: "state_output",
        key: &["verb", "noun_kind"],
        columns: BEHAVIOUR,
    },
    Shape {
        name: "model_output",
        key: &["verb", "noun_kind"],
        columns: BEHAVIOUR,
    },
    Shape {
        name: "supervisory",
        key: &["id"],
        columns: &[
            ("id", Text, true),
            ("conditions", Json, true),
            ("action_kind", Text, true),
            ("action", Text, false),
            ("receives", Text, true),
            ("saves", Text, false),
            ("side_effects", Json, true),
            ("approved_by", Text, true),
            ("approved_at", Text, true),
        ],
    },
    Shape {
        name: "risky_words",
        key: &["word", "risky_verb"],
        columns: &[
            ("word", Text, true),
            ("risky_verb", Text, true),
            ("source", Text, true),
        ],
    },
    Shape {
        name: "tools",
        key: &["name"],
        columns: &[
            ("name", Text, true),
            ("script", Text, true),
            ("sha256", Text, true),
            ("side_effects", Json, true),
            ("placement", Text, true),
            ("translate_returns", Boolean, true),
            ("timeout_ms", Integer, true),
            ("approved_by", Text, true),
            ("approved_at", Text, true),
        ],
    },
    Shape {
        name: "settings",
        key: &["name"],
        columns: &[("name", Text, true), ("value", Integer, true)],
    },
    Shape {
        name: ROUTES,
        key: &["position"],
        columns: &[
            ("position", Integer, true),
            ("caller_kind", Text, true),
            ("caller", Integer, true),
            ("loop", Text, true),
            ("approved_by", Text, true),
            ("approved_at", Text, true),
        ],
    },
    Shape {
        name: QUERIES,
        key: &["name"],
        columns: &[
            ("name", Text, true),
            ("purpose", Text, true),
            ("words", Json, true),
            ("statement", Text, true),
            ("parameters", Json, true),
            ("most_rows", Integer, true),
            ("sql", Text, true),
            ("translate_returns", Boolean, true),
            ("frame", Text, false),
            ("approved_by", Text, true),
            ("approved_at", Text, true),
        ],
    },
];

/// The eight vocabulary tables: every fixed table but `routes` and `queries`.
pub fn vocabulary_tables() -> &'static [Shape] {
    &FIXED[..8]
}

/// The shape of `name`, where it is a fixed table's.
pub fn shape(name: &str) -> Option<&'static Shape> {
    FIXED.iter().find(|s| s.name == name)
}

/// **A declared table held to its fixed shape**, where it is one of
/// them: no search index, each column of the shape's, of its type and flag, then none of
/// the shape's missing, then the key. `at` is the table's place,
/// `table.<n>`.
pub fn judge(table: &Table, at: &str) -> Result<(), Refused> {
    let Some(shape) = shape(&table.name) else {
        return Ok(());
    };
    if table.search.is_some() {
        return Err(refused(
            Word::BadValue,
            format!("{at}.search"),
            format!(
                "is not a member of {}: no fixed table carries a search index",
                shape.name
            ),
        ));
    }
    for (m, column) in table.columns.iter().enumerate() {
        let column_at = format!("{at}.column.{m}");
        let Some((_, column_type, required)) = shape
            .columns
            .iter()
            .find(|(name, _, _)| *name == column.name)
        else {
            return Err(refused(
                Word::BadValue,
                format!("{column_at}.name"),
                format!(
                    "is not a column of {}, whose shape is fixed in every agent",
                    shape.name
                ),
            ));
        };
        if column.column_type != *column_type {
            return Err(refused(
                Word::BadValue,
                format!("{column_at}.type"),
                format!("is {} in {}", column_type.as_str(), shape.name),
            ));
        }
        if column.required != *required {
            return Err(refused(
                Word::BadValue,
                format!("{column_at}.required"),
                format!("is {required} in {}", shape.name),
            ));
        }
    }
    if let Some((name, _, _)) = shape
        .columns
        .iter()
        .find(|(name, _, _)| table.column(name).is_none())
    {
        return Err(refused(
            Word::BadValue,
            format!("{at}.column"),
            format!("lacks {name}, a column of {} in every agent", shape.name),
        ));
    }
    let key: Vec<&str> = table.key.columns().iter().map(String::as_str).collect();
    if key != shape.key {
        return Err(refused(
            Word::BadValue,
            format!("{at}.key"),
            format!("is {} in {}", shape.key.join(" then "), shape.name),
        ));
    }
    Ok(())
}

/// **The eight vocabulary tables together or not at all**: a file that
/// declares some of them and not all is refused `BadValue` naming `table`,
/// its sentence naming the first one missing.
pub fn judge_together(tables: &[Table]) -> Result<(), Refused> {
    let declared = |name: &str| tables.iter().any(|t| t.name == name);
    let eight = vocabulary_tables();
    if !eight.iter().any(|s| declared(s.name)) {
        return Ok(());
    }
    match eight.iter().find(|s| !declared(s.name)) {
        None => Ok(()),
        Some(missing) => Err(refused(
            Word::BadValue,
            "table",
            format!(
                "declares the eight vocabulary tables together or none of them, and lacks {}",
                missing.name
            ),
        )),
    }
}
