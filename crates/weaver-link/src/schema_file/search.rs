//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! **A table's search index**, `[table.search]` (Spec 6.4; WeaverAgent's
//! `weaver-types-Spec` section 2.1, held beside this module's parent as
//! read): the engine's FTS5 table over a declared table's rows, which the
//! agent's state member stands and keeps and a named query reads by its
//! name, `<name> MATCH :q`. The judgment is the agent's (`weaver-types`
//! `config/schema/parse.rs` at [`super::SCHEMA_FILE_READ_AT`]), in its
//! order.

use toml::Value as Toml;

use super::{
    COLUMNS_BOUND, Column, ColumnType, Refused, Table, TableKey, Word, is_reserved, join, name_of,
    only, refused,
};

/// **The suffixes of the five names the engine holds beside each index**,
/// its shadow tables, which no table and no index of the file takes.
pub const SHADOW_SUFFIXES: [&str; 5] = ["_data", "_idx", "_content", "_docsize", "_config"];

/// **The names neither an index nor its columns take**, which the engine
/// keeps for itself in every index. A table may be named so.
pub const RESERVED_NAMES: [&str; 2] = ["rank", "rowid"];

/// The one tokenizer, the engine's default with no argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tokenizer {
    Unicode61,
}

impl Tokenizer {
    pub fn as_str(self) -> &'static str {
        match self {
            Tokenizer::Unicode61 => "unicode61",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    pub name: String,
    /// 1 to 32 of the table's `text` columns, each once.
    pub columns: Vec<String>,
    /// As the file states it; none reads as [`Tokenizer::Unicode61`].
    pub tokenizer: Option<Tokenizer>,
}

/// **A table's `search`**, judged against its key and its columns; `taken`
/// answers whether a table or an index of the file, its own table among
/// them, holds a name.
pub(super) fn search_of(
    value: &Toml,
    at: &str,
    key: &TableKey,
    columns: &[Column],
    taken: &dyn Fn(&str) -> bool,
) -> Result<Search, Refused> {
    let entry = value
        .as_table()
        .ok_or_else(|| refused(Word::BadValue, at, "is not a table"))?;
    only(entry, at, &["name", "columns", "tokenizer"])?;
    let name = name_of(entry, at)?;
    if is_reserved(&name) || RESERVED_NAMES.contains(&name.as_str()) {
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
            "names a table or a search index of the file",
        ));
    }
    let here = join(at, "columns");
    let items = match entry.get("columns") {
        None => return Err(refused(Word::MissingField, here, "is required")),
        Some(Toml::Array(items)) => items,
        Some(_) => return Err(refused(Word::BadValue, here, "is a list")),
    };
    if items.is_empty() || items.len() > COLUMNS_BOUND {
        return Err(refused(
            Word::BadValue,
            here,
            format!("lists 1 to {COLUMNS_BOUND} of the table's columns"),
        ));
    }
    let mut searched: Vec<String> = Vec::with_capacity(items.len());
    for (m, item) in items.iter().enumerate() {
        let admitted = item.as_str().filter(|named| {
            columns
                .iter()
                .any(|c| c.name == *named && c.column_type == ColumnType::Text)
                && *named != name
                && !RESERVED_NAMES.contains(named)
                && !searched.iter().any(|held| held == named)
        });
        match admitted {
            Some(named) => searched.push(named.to_owned()),
            None => {
                return Err(refused(
                    Word::BadValue,
                    format!("{here}.{m}"),
                    "names a text column of the table, once, and never rank, rowid or the index's own name",
                ));
            }
        }
    }
    let tokenizer = match entry.get("tokenizer") {
        None => None,
        Some(Toml::String(named)) if named == "unicode61" => Some(Tokenizer::Unicode61),
        Some(_) => {
            return Err(refused(
                Word::BadValue,
                join(at, "tokenizer"),
                "is unicode61",
            ));
        }
    };
    let keyed_by_an_integer = key.one().is_some_and(|k| {
        columns
            .iter()
            .any(|c| c.name == k && c.column_type == ColumnType::Integer)
    });
    if !keyed_by_an_integer {
        return Err(refused(
            Word::BadValue,
            at,
            "stands on a table keyed by one integer column, by which the index holds each row",
        ));
    }
    Ok(Search {
        name,
        columns: searched,
        tokenizer,
    })
}

/// **The engine's five names beside each index**, judged once every name of
/// the file is read: none is a table's, an index's or one the store holds.
pub(super) fn judge_shadows(tables: &[Table]) -> Result<(), Refused> {
    let taken = |name: &str| is_reserved(name) || tables.iter().any(|t| t.holds_name(name));
    for (n, table) in tables.iter().enumerate() {
        let Some(search) = &table.search else {
            continue;
        };
        if let Some(shadow) = SHADOW_SUFFIXES
            .iter()
            .map(|suffix| format!("{}{suffix}", search.name))
            .find(|shadow| taken(shadow))
        {
            return Err(refused(
                Word::BadValue,
                format!("table.{n}.search.name"),
                format!("leaves {shadow} to the engine, which holds it beside the index"),
            ));
        }
    }
    Ok(())
}
