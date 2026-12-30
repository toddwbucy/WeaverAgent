//! **A row of a declared table, judged by its columns** (Spec 6.4;
//! WeaverAgent's `weaver-admin-operator-contract` section 8.16, an entry
//! that names a table): one JSON object holding only the table's columns,
//! each at most once; the key column and every `required` column present
//! and not `null`; an `integer` column's value an integer from -2^63 to
//! 2^63 - 1, a `boolean` column's `true` or `false`, a `text` column's a
//! string, and a `json` column's any value of the write grammar. A person's
//! edit on the page and a CSV import's row are judged here alike.
//!
//! **The key's spelling**: a one-column key's value in its compact
//! spelling, and a two-column key's two values so spelled, as a JSON list
//! in the key's order (`["go","object"]`), which no one-column key's
//! spelling of a text value can equal.
//!
//! **The row's spelling is this crate's**: its present columns in the
//! table's order, each value in the write grammar's compact spelling, and a
//! column that is absent or `null` left out, since the two are the same
//! value to the table. A `json` column's object is spelled with its members
//! in sorted order (this crate's JSON map keeps no other), which JSON reads
//! as the same value.

use serde_json::{Map, Value};

use super::{ColumnType, Table};
use crate::state_value::{self, Written};

/// **A row judged**: its spelling, the key's spelling (above), and the
/// spelling's digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowValue {
    key: String,
    row: Written,
}

impl RowValue {
    /// The key's spelling: what the store holds one live row per.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The row object's compact spelling.
    pub fn spelling(&self) -> &str {
        self.row.spelling()
    }

    /// The spelling's SHA-256, lower-case hex.
    pub fn sha256(&self) -> String {
        self.row.sha256()
    }
}

/// **Why a row is refused**: the column it names, where one, and a
/// sentence for the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRefused {
    pub column: Option<String>,
    pub why: String,
}

impl std::fmt::Display for RowRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.column {
            Some(column) => write!(f, "{column}: {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

fn refused(column: Option<&str>, why: impl Into<String>) -> RowRefused {
    RowRefused {
        column: column.map(str::to_owned),
        why: why.into(),
    }
}

/// **A row's text judged**: JSON of the write grammar, one object, then
/// [`judge_object`].
pub fn judge_row(table: &Table, text: &str) -> Result<RowValue, RowRefused> {
    let written = state_value::written(text).map_err(|why| refused(None, why))?;
    match serde_json::from_str::<Value>(written.spelling()) {
        Ok(Value::Object(object)) => judge_object(table, &object),
        _ => Err(refused(
            None,
            "A row is one JSON object, its columns by name.",
        )),
    }
}

/// **A row's object judged** by the table's columns, and spelled.
pub fn judge_object(table: &Table, object: &Map<String, Value>) -> Result<RowValue, RowRefused> {
    if let Some(name) = object.keys().find(|k| table.column(k).is_none()) {
        return Err(refused(
            Some(name),
            format!("is not a column of the table {}", table.name),
        ));
    }
    let mut members: Vec<String> = Vec::new();
    let mut key_values: Vec<(&str, String)> = Vec::new();
    for column in &table.columns {
        let name = column.name.as_str();
        let value = match object.get(name) {
            None | Some(Value::Null) => {
                // An approval's two columns are left absent by a save and
                // written by Approve alone (`fixed_rows`); Install state
                // sends no row without them.
                let waits = super::fixed_rows::is_approval_column(&table.name, name)
                    && super::fixed::shape(&table.name).is_some();
                if (column.required && !waits) || table.key.holds(name) {
                    return Err(refused(Some(name), "is required and holds no value"));
                }
                continue;
            }
            Some(value) => value,
        };
        let fits = match column.column_type {
            ColumnType::Integer => value.is_i64(),
            ColumnType::Boolean => value.is_boolean(),
            ColumnType::Text => value.is_string(),
            ColumnType::Json => true,
        };
        if !fits {
            return Err(refused(
                Some(name),
                match column.column_type {
                    ColumnType::Integer => "holds an integer from -2^63 to 2^63 - 1",
                    ColumnType::Boolean => "holds true or false",
                    ColumnType::Text => "holds text",
                    ColumnType::Json => unreachable!("a json column takes any value"),
                },
            ));
        }
        let spelled =
            serde_json::to_string(value).map_err(|e| refused(Some(name), e.to_string()))?;
        let spelled = state_value::written(&spelled).map_err(|why| refused(Some(name), why))?;
        if table.key.holds(name) {
            key_values.push((name, spelled.spelling().to_owned()));
        }
        members.push(format!("\"{name}\":{}", spelled.spelling()));
    }
    let row = state_value::written(&format!("{{{}}}", members.join(",")))
        .map_err(|why| refused(None, why))?;
    let value_of = |name: &str| -> String {
        key_values
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
            .expect("each key column is required, so it was spelled")
    };
    let key = match &table.key {
        super::TableKey::One(name) => value_of(name),
        super::TableKey::Two([a, b]) => format!("[{},{}]", value_of(a), value_of(b)),
    };
    Ok(RowValue { key, row })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_file::parse;

    fn table() -> Table {
        let file = parse(
            br#"
[[table]]
name = "node"
key = "id"
[[table.column]]
name = "id"
type = "integer"
required = true
[[table.column]]
name = "label"
type = "text"
required = true
[[table.column]]
name = "done"
type = "boolean"
required = false
[[table.column]]
name = "tags"
type = "json"
required = false
"#,
        )
        .unwrap();
        file.tables[0].clone()
    }

    /// **A row is spelled in the table's order**, a `null` or absent
    /// column left out, a nested object's members sorted.
    #[test]
    fn a_row_is_spelled_by_the_table() {
        let row = judge_row(
            &table(),
            r#"{ "tags": {"b": 1, "a": [true]}, "done": null, "label": "x", "id": 7 }"#,
        )
        .unwrap();
        assert_eq!(
            row.spelling(),
            r#"{"id":7,"label":"x","tags":{"a":[true],"b":1}}"#
        );
        assert_eq!(row.key(), "7");
        assert_eq!(row.sha256().len(), 64);
    }

    /// **Each rule refuses, naming its column.**
    #[test]
    fn each_column_rule_refuses() {
        for (text, column) in [
            (r#"{"id": 1, "label": "x", "other": 1}"#, Some("other")),
            (r#"{"label": "x"}"#, Some("id")),
            (r#"{"id": 1, "label": null}"#, Some("label")),
            (r#"{"id": "1", "label": "x"}"#, Some("id")),
            (r#"{"id": 18446744073709551615, "label": "x"}"#, Some("id")),
            (r#"{"id": 1, "label": 2}"#, Some("label")),
            (r#"{"id": 1, "label": "x", "done": 1}"#, Some("done")),
            (r#"{"id": 1.5, "label": "x"}"#, None),
            (r#"[1]"#, None),
            (r#"{"id": 1, "label": "x""#, None),
        ] {
            let r = judge_row(&table(), text).expect_err(text);
            assert_eq!(r.column.as_deref(), column, "{text}: {r}");
        }
    }

    /// **A two-column key is spelled as a list of its two values**, in the
    /// key's order whatever the table's column order, each in its compact
    /// spelling; either missing is refused, as a required column is.
    ///
    /// Perturbation: spell the key from its first column alone, and the
    /// two rows sharing a verb share a key.
    #[test]
    fn a_two_column_key_is_spelled_as_a_list() {
        let table = crate::schema_file::fixed::shape("gate_input")
            .unwrap()
            .table();
        let row = |verb: &str, kind: &str| {
            format!(
                r#"{{"noun_kind":"{kind}","verb":"{verb}","action_kind":"query","receives":"turn","side_effects":[],"chains_to":[]}}"#
            )
        };
        let a = judge_row(&table, &row("go", "object")).unwrap();
        let b = judge_row(&table, &row("go", "place")).unwrap();
        assert_eq!(a.key(), r#"["go","object"]"#);
        assert_eq!(b.key(), r#"["go","place"]"#);
        assert!(
            a.spelling()
                .starts_with(r#"{"verb":"go","noun_kind":"object","#),
            "{}",
            a.spelling()
        );
        let missing = judge_row(
            &table,
            r#"{"verb":"go","action_kind":"query","receives":"turn","side_effects":[],"chains_to":[]}"#,
        )
        .unwrap_err();
        assert_eq!(missing.column.as_deref(), Some("noun_kind"));
    }
}
