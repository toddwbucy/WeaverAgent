//! **A loop's change of a declared table's row**, per `weaver-state-Spec`
//! section 4: what an append or a prepared write would do, judged before the
//! record is made ([`prepare`]), and the write itself, run in the landing's
//! transaction only where the row is still the one the record names
//! ([`land_write`]). A number the store assigned once is never assigned again
//! ([`next_number`]).

use std::collections::BTreeMap;

use rusqlite::Connection;
use rusqlite::types::{Value, ValueRef};
use weaver_types::write_grammar::{Strict, WRITTEN_BOUND, parse_strict, quoted};
use weaver_types::{ColumnType, DeclaredTable, WriteAction};

use super::RowsFault;
use crate::store::{FillInput, PrepareAnswer, PreparedChange, ProvenAppend, ProvenWrite};

/// **An append or a write of the laid schema**, as one thing a loop names.
#[derive(Clone, Copy)]
pub(crate) enum Change<'a> {
    Append(&'a ProvenAppend),
    Write(&'a ProvenWrite),
}

/// A change held past the borrow of the store, for the landing's transaction.
pub(crate) enum OwnedChange {
    Append(ProvenAppend),
    Write(ProvenWrite),
}

impl OwnedChange {
    pub(crate) fn borrowed(&self) -> Change<'_> {
        match self {
            OwnedChange::Append(append) => Change::Append(append),
            OwnedChange::Write(write) => Change::Write(write),
        }
    }
}

impl<'a> Change<'a> {
    pub(crate) fn owned(self) -> OwnedChange {
        match self {
            Change::Append(append) => OwnedChange::Append(append.clone()),
            Change::Write(write) => OwnedChange::Write(write.clone()),
        }
    }

    pub(crate) fn does(self) -> WriteAction {
        match self {
            Change::Append(_) => WriteAction::Add,
            Change::Write(write) => write.does,
        }
    }

    pub(crate) fn table(self) -> &'a str {
        match self {
            Change::Append(append) => &append.table,
            Change::Write(write) => &write.table,
        }
    }

    fn sql(self) -> &'a str {
        match self {
            Change::Append(append) => &append.sql,
            Change::Write(write) => &write.sql,
        }
    }

    fn columns(self) -> &'a [String] {
        match self {
            Change::Append(append) => &append.columns,
            Change::Write(write) => &write.columns,
        }
    }

    fn fills(self) -> &'a [(String, FillInput)] {
        match self {
            Change::Append(append) => &append.fills,
            Change::Write(write) => &write.fills,
        }
    }

    /// The key's column where the store assigns the row's number.
    fn numbered(self) -> Option<&'a str> {
        match self {
            Change::Append(append) => Some(&append.numbered),
            Change::Write(write) => write.numbered.as_deref(),
        }
    }

    /// Whether the harness fills `column`.
    fn filled(self, column: &str) -> bool {
        self.fills().iter().any(|(name, _)| name == column)
    }
}

/// One column's value as it binds: its JSON type is the column's, and `null`
/// stands only where the column may be empty, which no key's may. The parse holds an append and a
/// write to `text` and `integer` columns, so no other type binds. `None` is a
/// value the column does not take.
fn binding(column: &weaver_types::DeclaredColumn, value: &Strict) -> Option<Value> {
    match (column.column_type, value) {
        (_, Strict::Null) => (!column.required).then_some(Value::Null),
        (ColumnType::Text, Strict::Str(text)) => Some(Value::Text(text.clone())),
        (ColumnType::Integer, Strict::Int(number)) => {
            Some(Value::Integer(i64::try_from(*number).ok()?))
        }
        (ColumnType::Integer, Strict::Neg(number)) => Some(Value::Integer(*number)),
        _ => None,
    }
}

/// **The values bound by their columns**, or `None` where they are not the
/// change's: each member a column `named` admits, named once, of that column's
/// type. A column left out is empty, which an add alone may do and only where
/// the table lets it be; a change and a remove name every column they take, so
/// nothing is emptied by being left out.
fn bindings<'a>(
    change: Change<'a>,
    table: &DeclaredTable,
    values: &[(String, Strict)],
    named: impl Fn(&str) -> bool,
) -> Option<BTreeMap<&'a str, Value>> {
    let columns: Vec<&'a str> = change
        .columns()
        .iter()
        .map(String::as_str)
        .filter(|column| named(column))
        .collect();
    let mut bound = BTreeMap::new();
    for (name, value) in values {
        let name = columns.iter().find(|column| *column == name)?;
        let column = table.column.iter().find(|each| each.name == *name)?;
        if bound.insert(*name, binding(column, value)?).is_some() {
            return None;
        }
    }
    for name in columns {
        if bound.contains_key(name) {
            continue;
        }
        let column = table.column.iter().find(|each| each.name == name)?;
        if change.does() != WriteAction::Add || column.required {
            return None;
        }
        bound.insert(name, Value::Null);
    }
    Some(bound)
}

/// **The row that stands under a key, spelled whole**: an object of every
/// column in the table's order, an empty one `null`, a `boolean` as `true` or
/// `false`, and a `json` column's text as a string, so the spelling is one
/// line whatever the text holds.
fn row_at(
    connection: &Connection,
    table: &DeclaredTable,
    bound: &BTreeMap<&str, Value>,
) -> Result<Option<String>, rusqlite::Error> {
    let columns: Vec<String> = table
        .column
        .iter()
        .map(|column| format!("\"{}\"", column.name))
        .collect();
    let key: Vec<String> = table
        .key
        .columns()
        .iter()
        .map(|column| format!("\"{column}\" = :{column}"))
        .collect();
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {} FROM \"{}\" WHERE {}",
        columns.join(", "),
        table.name,
        key.join(" AND ")
    ))?;
    for column in table.key.columns() {
        let index = statement
            .parameter_index(&format!(":{column}"))?
            .ok_or(rusqlite::Error::InvalidQuery)?;
        statement.raw_bind_parameter(index, bound.get(column.as_str()).unwrap_or(&Value::Null))?;
    }
    let mut rows = statement.raw_query();
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let mut spelled = Vec::with_capacity(table.column.len());
    for (index, column) in table.column.iter().enumerate() {
        let value = match row.get_ref(index)? {
            ValueRef::Null => "null".to_string(),
            ValueRef::Integer(number) if column.column_type == ColumnType::Boolean => {
                (number != 0).to_string()
            }
            ValueRef::Integer(number) => number.to_string(),
            ValueRef::Text(text) => {
                quoted(std::str::from_utf8(text).map_err(rusqlite::Error::Utf8Error)?)
            }
            // A `STRICT` table holds neither under the four declared types.
            ValueRef::Real(_) | ValueRef::Blob(_) => return Err(rusqlite::Error::InvalidQuery),
        };
        spelled.push(format!("{}:{value}", quoted(&column.name)));
    }
    Ok(Some(format!("{{{}}}", spelled.join(","))))
}

/// **What a change would do, judged before any record of it stands**
/// (`weaver-state-Spec` section 4, the `prepare` ask): the values are the
/// change's own, the row a change or a remove names stands, and the row an add
/// names does not. It changes nothing.
pub(crate) fn prepare(
    connection: &Connection,
    table: &DeclaredTable,
    change: Change<'_>,
    values: &[(String, Strict)],
) -> Result<PrepareAnswer, rusqlite::Error> {
    let Some(bound) = bindings(change, table, values, |column| !change.filled(column)) else {
        return Ok(PrepareAnswer::Refused("values"));
    };
    let standing = match change.numbered() {
        // The store assigns the key, so no row stands under it.
        Some(_) if change.does() == WriteAction::Add => None,
        _ => row_at(connection, table, &bound)?,
    };
    let before = match (change.does(), standing) {
        (WriteAction::Add, Some(_)) => return Ok(PrepareAnswer::Refused("row-stands")),
        (WriteAction::Add, None) => None,
        (_, None) => return Ok(PrepareAnswer::Refused("no-row")),
        // The record holds the old row whole or the write is not made.
        (_, Some(row)) if row.len() > WRITTEN_BOUND => {
            return Ok(PrepareAnswer::Refused("values"));
        }
        (_, Some(row)) => Some(row),
    };
    Ok(PrepareAnswer::Prepared(PreparedChange {
        does: change.does(),
        table: change.table().to_string(),
        fills: change.fills().to_vec(),
        before,
    }))
}

/// **Run one change in the landing's transaction**, per `weaver-state-Spec`
/// section 4: the record's `values` bound by column, the row still the one
/// `before` spells where it changes or removes one, and exactly one row
/// reached. Anything else is the record's fault, and the caller rolls the
/// landing back whole.
pub(crate) fn land_write(
    transaction: &Connection,
    table: &DeclaredTable,
    change: Change<'_>,
    values: &str,
    before: Option<&str>,
    removed_through: Option<i64>,
) -> Result<Option<String>, RowsFault> {
    let shape = |why: &str| RowsFault::Shape(format!("a write of {} {why}", table.name));
    let Ok(Strict::Object(members)) = parse_strict(values.as_bytes()) else {
        return Err(shape("whose values are not one object"));
    };
    let bound = bindings(change, table, &members, |_| true)
        .ok_or_else(|| shape("whose values are not the ones it binds"))?;
    if change.does() != WriteAction::Add {
        let standing = row_at(transaction, table, &bound).map_err(RowsFault::Engine)?;
        let same = match (standing, before) {
            (Some(standing), Some(before)) => {
                let parsed = |row: &str| serde_json::from_str::<serde_json::Value>(row).ok();
                parsed(&standing).is_some() && parsed(&standing) == parsed(before)
            }
            _ => false,
        };
        if !same {
            return Err(shape("whose row is no longer the one before it"));
        }
    }
    let number = match change.numbered() {
        Some(key) if change.does() == WriteAction::Add => {
            Some((key, next_number(transaction, table, key, removed_through)?))
        }
        _ => None,
    };
    let mut statement = transaction
        .prepare_cached(change.sql())
        .map_err(RowsFault::Engine)?;
    let numbered = number.map(|(key, next)| (key, next.map_or(Value::Null, Value::Integer)));
    for (column, value) in bound.into_iter().chain(numbered) {
        let index = statement
            .parameter_index(&format!(":{column}"))
            .map_err(RowsFault::Engine)?
            .ok_or_else(|| shape("that binds no such column"))?;
        statement
            .raw_bind_parameter(index, value)
            .map_err(RowsFault::Engine)?;
    }
    if statement.raw_execute().map_err(RowsFault::Engine)? != 1 {
        return Err(shape("that reaches other than one row"));
    }
    if change.does() == WriteAction::Remove {
        return Ok(None);
    }
    Ok(members.into_iter().find_map(|(name, value)| match value {
        Strict::Str(origin) if name == "origin" => Some(origin),
        _ => None,
    }))
}

/// **The number of a new row where one at or above the table's highest was
/// removed**: the one after the highest ever removed, so a number names one row
/// for good (`weaver-state-Spec` section 4). `None` leaves it to the engine,
/// which gives the one after the highest that stands.
fn next_number(
    transaction: &Connection,
    table: &DeclaredTable,
    key: &str,
    removed_through: Option<i64>,
) -> Result<Option<i64>, RowsFault> {
    let Some(removed) = removed_through else {
        return Ok(None);
    };
    let highest: Option<i64> = transaction
        .query_row(
            &format!("SELECT max(\"{key}\") FROM \"{}\"", table.name),
            [],
            |row| row.get(0),
        )
        .map_err(RowsFault::Engine)?;
    Ok(match highest {
        Some(highest) if highest > removed => None,
        _ => removed.checked_add(1),
    })
}

/// The number a removed row held, read from its `before`.
pub(crate) fn number_of(key: &str, before: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(before)
        .ok()?
        .get(key)?
        .as_i64()
}

/// **Each numbered table's highest removed number**, read from the
/// `state.remove` records the store holds, once after a restore stands them.
pub(crate) fn read_removed(
    connection: &Connection,
    numbered: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, i64>, rusqlite::Error> {
    let mut removed = BTreeMap::new();
    if numbered.is_empty() {
        return Ok(removed);
    }
    let mut statement = connection.prepare(
        "SELECT e.id, f.key, f.value FROM event AS e JOIN field AS f ON f.event_id = e.id
         WHERE e.kind = 'state.remove' AND f.key IN ('table', 'before')",
    )?;
    let mut held: BTreeMap<i64, (Option<String>, Option<String>)> = BTreeMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let entry = held.entry(row.get(0)?).or_default();
        let value: String = row.get(2)?;
        match row.get_ref(1)?.as_str()? {
            "table" => entry.0 = serde_json::from_str(&value).ok(),
            _ => entry.1 = Some(value),
        }
    }
    for (table, before) in held.into_values() {
        let (Some(table), Some(before)) = (table, before) else {
            continue;
        };
        let number = numbered.get(&table).and_then(|key| number_of(key, &before));
        if let Some(number) = number {
            raise(&mut removed, table, number);
        }
    }
    Ok(removed)
}

/// Hold `number` where it is above the one held.
pub(crate) fn raise(removed: &mut BTreeMap<String, i64>, table: String, number: i64) {
    removed
        .entry(table)
        .and_modify(|held| *held = (*held).max(number))
        .or_insert(number);
}
