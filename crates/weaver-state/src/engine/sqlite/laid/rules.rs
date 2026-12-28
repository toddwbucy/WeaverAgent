//! **The operator's trace filter rules in the embedded engine**, per
//! `weaver-state-Spec` sections 3 and 4 (`state-management-spec-16`): each
//! rule's one `INSERT` built from its copies and proved at open, and the rules
//! run on a line inside its landing's transaction, each row in a save point of
//! its own. The rules are the laid schema's, so nothing here chooses what a
//! line leaves in a table.

use rusqlite::types::{Value, ValueRef};
use weaver_types::{RuleCondition, RuleValue, TraceRule};

use super::*;
use crate::filter::{RULE_ROW_BOUND, RULE_TABLES_BOUND, RuleLanding, RuleRefusal};
use crate::store::{Distillate, ProvenCopy, ProvenRule};

/// **The three columns the member fills and no rule copies**
/// (`state-management-spec-16` TF-ROW), each a required `text` column.
const FILLED: [&str; 3] = ["event_run", "event_sequence", "origin"];

/// **The mark every rule's row carries**, whatever text the row holds
/// (`state-management-spec-16` TF-ROW).
pub(crate) const FILTER_ORIGIN: &str = "filter";

/// **Prove every rule**, per `weaver-state-Spec` section 3, on the scratch
/// connection the queries and the appends were proved on, after them: each
/// one's statement built from its copies and the three filled columns, and
/// prepared under the authorizer that allows inserting into that one table and
/// nothing else ([`prove_insert`]). A trigger on the table writes elsewhere,
/// so a rule on a table that carries one does not prove. Answers the proven
/// rules in the file's order, or the first that does not prove.
pub(crate) fn prove_rules(
    scratch: &Connection,
    schema: &SchemaFile,
) -> Result<Vec<ProvenRule>, SchemaRefusal> {
    let mut proven = Vec::with_capacity(schema.rule.len());
    for rule in &schema.rule {
        let refused = |fault: String| SchemaRefusal::Rule {
            name: rule.name.clone(),
            fault,
        };
        let built = rule_statement(schema, rule).map_err(refused)?;
        match prove_insert(scratch, &built.table, &built.sql) {
            Ok(()) => proven.push(built),
            Err(InsertFault::Store(e)) => {
                return Err(SchemaRefusal::Store {
                    fault: format!("the store failed under rule {}: {e}", rule.name),
                });
            }
            Err(InsertFault::Refused(why)) => return Err(refused(why)),
        }
    }
    Ok(proven)
}

/// One rule's statement and what its landing reads, built from its copies, or
/// why the rule is refused before any statement is prepared: the backstop to
/// the parse, which judged the same file.
fn rule_statement(schema: &SchemaFile, rule: &TraceRule) -> Result<ProvenRule, String> {
    if weaver_types::fixed_table(&rule.table).is_some() {
        return Err(format!("its table {} is one of the nine", rule.table));
    }
    let Some(table) = schema.table.iter().find(|t| t.name == rule.table) else {
        return Err(format!("its table {} is not declared", rule.table));
    };
    if !schema.access(&table.name).adds() {
        return Err(format!("{}'s access takes no row", table.name));
    }
    if schema.write.iter().any(|w| w.table == table.name) {
        return Err(format!("its table {} takes prepared writes", table.name));
    }
    if schema.append.iter().any(|a| a.table == table.name) {
        return Err(format!("its table {} takes appends", table.name));
    }
    let Some(key) = integer_key(table) else {
        return Err(format!("{}'s key is not one integer column", table.name));
    };
    for filled in FILLED {
        if !table
            .column
            .iter()
            .any(|c| c.name == filled && c.column_type == ColumnType::Text && c.required)
        {
            return Err(format!(
                "{} carries no required text {filled} column",
                table.name
            ));
        }
    }
    let mut copies: Vec<ProvenCopy> = Vec::with_capacity(rule.copy.len());
    for copy in &rule.copy {
        if copy.column == key || FILLED.contains(&copy.column.as_str()) {
            return Err(format!("it copies {}, which the member fills", copy.column));
        }
        if copies.iter().any(|held| held.column == copy.column) {
            return Err(format!("it copies {} twice", copy.column));
        }
        let Some(column) = table.column.iter().find(|c| c.name == copy.column) else {
            return Err(format!("{} has no column {}", table.name, copy.column));
        };
        copies.push(ProvenCopy {
            column: column.name.clone(),
            column_type: column.column_type,
            required: column.required,
            path: copy.path.clone(),
        });
    }
    let columns: Vec<&str> = copies
        .iter()
        .map(|copy| copy.column.as_str())
        .chain(FILLED)
        .collect();
    let sql = insert_statement(&table.name, &columns);
    Ok(ProvenRule {
        name: rule.name.clone(),
        kind: rule.kind.clone(),
        conditions: rule.conditions.clone(),
        table: table.name.clone(),
        copies,
        sql,
    })
}

/// **Run the laid rules on one line, inside its landing's transaction**
/// (`state-management-spec-16` TF-RUN), after the event row and its field
/// rows: in the file's order, each rule of the line's kind whose every
/// condition holds. Each row lands in a save point of its own, so a refused
/// one rolls back alone and is an outcome, never a fault. `tables_size` is the
/// sum the rules' tables stand at, raised by each row that lands here; the
/// caller keeps it only where the transaction commits. An `Err` is a store
/// that failed, which is the landing's failure.
pub(crate) fn run_rules(
    transaction: &mut rusqlite::Transaction<'_>,
    rules: &[ProvenRule],
    distillate: &Distillate,
    tables_size: &mut u64,
) -> Result<Vec<RuleLanding>, rusqlite::Error> {
    let mut landings = Vec::new();
    for rule in rules {
        if rule.kind != distillate.kind
            || !rule.conditions.iter().all(|each| holds(distillate, each))
        {
            continue;
        }
        let result = match bind_row(rule, distillate, *tables_size) {
            Err(refusal) => Err(refusal),
            Ok((values, size)) => land_row(transaction, rule, distillate, values)?.inspect(|_| {
                *tables_size += size;
            }),
        };
        landings.push(RuleLanding {
            rule: rule.name.clone(),
            result,
        });
    }
    Ok(landings)
}

/// A payload member of the line by its path, as the frame spells its value: in
/// the operator's pairs or in the pairs carried for the rules.
fn member<'a>(distillate: &'a Distillate, path: &str) -> Option<&'a str> {
    distillate
        .pairs
        .iter()
        .chain(&distillate.carried)
        .find(|(key, _)| key == path)
        .map(|(_, value)| value.as_str())
}

/// **Whether a condition holds on the line**: its member is a JSON value of
/// the same type as `equals` and equal to it. A member the line does not hold,
/// an object or an array equals nothing.
fn holds(distillate: &Distillate, condition: &RuleCondition) -> bool {
    let Some(raw) = member(distillate, &condition.path) else {
        return false;
    };
    match &condition.equals {
        RuleValue::Text(text) => {
            serde_json::from_str::<String>(raw).is_ok_and(|held| held == *text)
        }
        RuleValue::Integer(n) => serde_json::from_str::<i64>(raw).is_ok_and(|held| held == *n),
        RuleValue::Boolean(b) => serde_json::from_str::<bool>(raw).is_ok_and(|held| held == *b),
    }
}

/// **The value a copy takes, as its JSON spelling**: one of the envelope's five
/// members, spelled as the envelope spells it, a string each, or the payload
/// member by its path. `None` where the line does not hold it.
fn copied<'a>(distillate: &'a Distillate, path: &str) -> Option<std::borrow::Cow<'a, str>> {
    let envelope = match path {
        "envelope.session" => Some(distillate.session.clone()),
        "envelope.run" => Some(distillate.run.clone()),
        "envelope.turn" => return distillate.turn.as_deref().map(|turn| quoted(turn).into()),
        "envelope.kind" => Some(distillate.kind.clone()),
        "envelope.sequence" => Some(distillate.sequence.to_string()),
        _ => None,
    };
    match envelope {
        Some(text) => Some(quoted(&text).into()),
        None => member(distillate, path).map(Into::into),
    }
}

/// **One row's copied values bound, or why the row is refused before the
/// insert**: each copy in the rule's order, then the row's bound over the
/// spellings as carried, then the tables' bound over the values as their
/// columns hold them. Answers the values and what the row adds to the tables'
/// sum.
fn bind_row(
    rule: &ProvenRule,
    distillate: &Distillate,
    tables_size: u64,
) -> Result<(Vec<Value>, u64), RuleRefusal> {
    let mut values = Vec::with_capacity(rule.copies.len());
    let (mut row, mut held) = (0usize, 0u64);
    for copy in &rule.copies {
        let Some(raw) = copied(distillate, &copy.path) else {
            if distillate.left_out(&copy.path) {
                return Err(RuleRefusal::RowTooLarge);
            }
            if copy.required {
                return Err(RuleRefusal::MissingMember);
            }
            values.push(Value::Null);
            continue;
        };
        let value = taken(copy.column_type, &raw).ok_or(RuleRefusal::TypeMismatch)?;
        row += raw.len();
        held += stored_size(copy.column_type, ValueRef::from(&value));
        values.push(value);
    }
    if row > RULE_ROW_BOUND {
        return Err(RuleRefusal::RowTooLarge);
    }
    if tables_size + held > RULE_TABLES_BOUND {
        return Err(RuleRefusal::TablesFull);
    }
    Ok((values, held))
}

/// **A copied value as its column takes it**, by `state-management-spec-16`
/// section 3's table of types, or `None` for a type mismatch: `text` a JSON
/// string, `integer` a JSON integer or a string of decimal digits inside a
/// signed 64-bit integer, `boolean` a JSON boolean, and `json` any value in its
/// spelling as carried.
fn taken(column_type: ColumnType, raw: &str) -> Option<Value> {
    match column_type {
        ColumnType::Text => serde_json::from_str::<String>(raw).ok().map(Value::Text),
        ColumnType::Integer => serde_json::from_str::<i64>(raw)
            .ok()
            .or_else(|| {
                let digits = serde_json::from_str::<String>(raw).ok()?;
                (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| digits.parse().ok())?
            })
            .map(Value::Integer),
        ColumnType::Boolean => serde_json::from_str::<bool>(raw)
            .ok()
            .map(|flag| Value::Integer(i64::from(flag))),
        ColumnType::Json => Some(Value::Text(raw.to_string())),
    }
}

/// **What one stored value counts in the tables' sum**: its JSON spelling as
/// its column holds it, the one measure the landing and the open both take, so
/// a restore stands the sum the landings left (`weaver-state-Spec` section 3).
/// A null counts nothing.
fn stored_size(column_type: ColumnType, value: ValueRef<'_>) -> u64 {
    let size = match value {
        ValueRef::Null => 0,
        ValueRef::Integer(flag) if column_type == ColumnType::Boolean => {
            if flag == 0 {
                "false".len()
            } else {
                "true".len()
            }
        }
        ValueRef::Integer(number) => number.to_string().len(),
        ValueRef::Real(number) => number.to_string().len(),
        ValueRef::Text(text) | ValueRef::Blob(text) if column_type == ColumnType::Json => {
            text.len()
        }
        ValueRef::Text(text) | ValueRef::Blob(text) => quoted(&String::from_utf8_lossy(text)).len(),
    };
    size as u64
}

/// **One row landed in a save point of its own**, the copied values and the
/// three filled columns bound by name. Answers the key the store assigned, or
/// the table's refusal with the save point rolled back alone. An `Err` is a
/// store that failed ([`store_failed`]) or a save point that did not open or
/// close.
fn land_row(
    transaction: &mut rusqlite::Transaction<'_>,
    rule: &ProvenRule,
    distillate: &Distillate,
    values: Vec<Value>,
) -> Result<Result<i64, RuleRefusal>, rusqlite::Error> {
    let filled = [
        distillate.run.clone(),
        distillate.sequence.to_string(),
        FILTER_ORIGIN.to_string(),
    ];
    let bound = values.into_iter().chain(filled.map(Value::Text));
    let mut savepoint = transaction.savepoint()?;
    let landed = savepoint
        .prepare_cached(&rule.sql)
        .and_then(|mut statement| statement.execute(rusqlite::params_from_iter(bound)));
    match landed {
        Ok(_) => {
            let row = savepoint.last_insert_rowid();
            savepoint.commit()?;
            Ok(Ok(row))
        }
        Err(e) if store_failed(&e) => Err(e),
        Err(_) => {
            savepoint.rollback()?;
            savepoint.commit()?;
            Ok(Err(RuleRefusal::LandingRefused))
        }
    }
}

/// **The rules' tables' sum, read from their rows** (`weaver-state-Spec`
/// section 3): every copied value of every table a rule names, a table two
/// rules fill counted once. Read at open from the rows the restore stood.
pub(crate) fn tables_size(
    connection: &Connection,
    declared: &BTreeMap<String, DeclaredTable>,
    rules: &[ProvenRule],
) -> Result<u64, rusqlite::Error> {
    let names: BTreeSet<&str> = rules.iter().map(|rule| rule.table.as_str()).collect();
    let mut sum = 0;
    for table in names.iter().filter_map(|name| declared.get(*name)) {
        let columns: Vec<&weaver_types::DeclaredColumn> = table
            .column
            .iter()
            .filter(|c| {
                !FILLED.contains(&c.name.as_str()) && !table.key.columns().contains(&c.name)
            })
            .collect();
        if columns.is_empty() {
            continue;
        }
        let names: Vec<String> = columns.iter().map(|c| format!("\"{}\"", c.name)).collect();
        let mut statement = connection.prepare(&format!(
            "SELECT {} FROM \"{}\"",
            names.join(", "),
            table.name
        ))?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            for (index, column) in columns.iter().enumerate() {
                sum += stored_size(column.column_type, row.get_ref(index)?);
            }
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod tests;
