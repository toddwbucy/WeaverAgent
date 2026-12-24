//! **A declared table's search index in the embedded engine**, per
//! `weaver-state-Spec` section 3, on the operator's approval of 2026-12-24:
//! the engine's FTS5 table over the table's rows, an external-content index
//! holding the terms and no second copy of the text, kept a function of the
//! rows by three triggers on the table and rebuilt at every adoption.

use std::collections::BTreeSet;

use rusqlite::Connection;
use weaver_types::{ColumnType, DeclaredTable, SchemaFile, SearchTokenizer, TableKey, TableSearch};

/// **The four shadow tables the engine stands beside an external-content
/// index**, by their suffixes, the module's own records. A query's run
/// admits the module's reads of them, and no proof does (section 4).
pub(crate) const MODULE_TABLES: [&str; 4] = ["_data", "_idx", "_docsize", "_config"];

/// **The one pragma the module itself asks**, in its read form, by which it
/// learns whether the store changed under the records it caches (section 4).
pub(crate) const MODULE_PRAGMA: &str = "data_version";

/// **One index's statements, in the order they stand**: the FTS5 table over
/// the table's rows by its key, then the three triggers that write it inside
/// whatever statement writes a row: the insert, the delete by the module's
/// `delete` command, the one way an external-content index forgets a row,
/// and the update, which is both. The floor's parse holds every name to the
/// identifier rule, and each is quoted besides. As the backstop to the
/// parse, a table whose key is not one `integer` column is refused, since
/// the index holds each row by it.
pub(crate) fn statements(
    table: &DeclaredTable,
    search: &TableSearch,
) -> Result<Vec<String>, String> {
    let key = match &table.key {
        TableKey::One(key)
            if table
                .column
                .iter()
                .any(|c| &c.name == key && c.column_type == ColumnType::Integer) =>
        {
            key
        }
        _ => {
            return Err(format!(
                "{}'s key is not one integer column, which its search index {} holds each row by",
                table.name, search.name
            ));
        }
    };
    let (name, on) = (&search.name, &table.name);
    let tokenizer = match search.tokenizer {
        SearchTokenizer::Unicode61 => "unicode61",
    };
    let quoted: Vec<String> = search.columns.iter().map(|c| format!("\"{c}\"")).collect();
    let of = |row: &str| -> String {
        std::iter::once(format!("{row}.\"{key}\""))
            .chain(search.columns.iter().map(|c| format!("{row}.\"{c}\"")))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let columns = quoted.join(", ");
    let insert = format!(
        "INSERT INTO \"{name}\" (rowid, {columns}) VALUES ({});",
        of("new")
    );
    let delete = format!(
        "INSERT INTO \"{name}\" (\"{name}\", rowid, {columns}) VALUES ('delete', {});",
        of("old")
    );
    Ok(vec![
        format!(
            "CREATE VIRTUAL TABLE \"{name}\" USING fts5({columns}, content = \"{on}\", \
             content_rowid = \"{key}\", tokenize = '{tokenizer}')"
        ),
        format!("CREATE TRIGGER \"{name}_ai\" AFTER INSERT ON \"{on}\" BEGIN {insert} END"),
        format!("CREATE TRIGGER \"{name}_ad\" AFTER DELETE ON \"{on}\" BEGIN {delete} END"),
        format!(
            "CREATE TRIGGER \"{name}_au\" AFTER UPDATE ON \"{on}\" BEGIN {delete} {insert} END"
        ),
    ])
}

/// The laid schema's search indexes by name, in the file's order.
pub(crate) fn names(schema: &SchemaFile) -> Vec<String> {
    schema
        .table
        .iter()
        .filter_map(|table| table.search.as_ref().map(|search| search.name.clone()))
        .collect()
}

/// **What a named query may read of the laid schema by name**: its declared
/// tables and their search indexes, and no shadow table (section 3).
pub(crate) fn readable(schema: &SchemaFile) -> BTreeSet<String> {
    schema
        .table
        .iter()
        .map(|table| table.name.clone())
        .chain(names(schema))
        .collect()
}

/// **The module's own tables**, each index's four shadow tables by name,
/// which a query's run admits the module's reads of (section 4).
pub(crate) fn module_tables(schema: &SchemaFile) -> BTreeSet<String> {
    names(schema)
        .iter()
        .flat_map(|name| {
            MODULE_TABLES
                .iter()
                .map(move |suffix| format!("{name}{suffix}"))
        })
        .collect()
}

/// **Rebuild each index from its table's rows**, by the module's `rebuild`
/// command, which discards the index's records and builds them again: the
/// adoption's, on the scratch copy, so the index a load stands is a function
/// of the rows it stands and never of the bytes an image carried (section 3).
pub(crate) fn rebuild(connection: &Connection, names: &[String]) -> rusqlite::Result<()> {
    for name in names {
        connection.execute(
            &format!("INSERT INTO \"{name}\" (\"{name}\") VALUES ('rebuild')"),
            [],
        )?;
    }
    Ok(())
}
