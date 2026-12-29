//! **The agent's laid schema in the embedded engine**, per `weaver-state-Spec`
//! section 3: each declared table stood beside `event` and `field` as a
//! `STRICT` table, each named query proved on a scratch connection under an
//! authorizer that allows reading alone, a table's search index stood with it
//! ([`search`]), and a `Seeding` run's rows landed in their table. The
//! operator's trace filter rules are the [`rules`] module's. The schema is
//! Weaver Web's and laid by admin, so nothing here writes, repairs or extends
//! one: a schema this engine cannot stand refuses whole.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use serde_json::value::RawValue;
use weaver_types::write_grammar::{Strict, parse_strict, quoted, written};
use weaver_types::{
    AppendInput, ColumnType, DeclaredTable, NamedAppend, NamedQuery, NamedWrite, ParameterType,
    SchemaFile, TableKey, WRITE_FILLED_COLUMNS, WriteAction, WriteFault,
};

use crate::store::{
    ProvenAppend, ProvenQuery, ProvenWrite, QUERY_ANSWER_BOUND, QUERY_LENGTH_BOUND, QueryAnswer,
    RowRefused, SchemaRefusal, TABLES_ANSWER_BOUND, origin_rank,
};

/// **The nine tables are checked at open**, per `weaver-state-Spec` section
/// 3, as the backstop to admin's `lay-schema`: the floor's check run again on
/// the parsed file before any table stands, refusing the first table out of
/// its one shape, or `vocabulary` where some of the eight stand and not all.
pub(crate) fn nine_tables(schema: &SchemaFile) -> Result<(), SchemaRefusal> {
    match weaver_types::fixed_tables_refusal(schema) {
        None => Ok(()),
        Some(name) => Err(SchemaRefusal::Table {
            fault: if name == "vocabulary" {
                "some of the eight vocabulary tables are declared and not all".into()
            } else {
                format!("{name} is not the shape weaver-types-Spec section 2.1 gives it")
            },
            name,
        }),
    }
}

pub(crate) mod rules;

/// **The tables a running agent's rows land in**: those some named append,
/// some prepared write or some rule of the file names, whose rows' origins
/// mark an answer.
fn marked_tables(schema: &SchemaFile) -> BTreeSet<String> {
    let appended = schema.append.iter().map(|a| a.table.clone());
    let ruled = schema.rule.iter().map(|r| r.table.clone());
    let written = schema.write.iter().map(|w| w.table.clone());
    appended.chain(ruled).chain(written).collect()
}

/// **One declared table's statement**: the table under its name, its key the
/// `PRIMARY KEY`, one column's or two as `PRIMARY KEY ("<a>", "<b>")` in the
/// order the file names them (`weaver-state-Spec` section 3), `text` as `TEXT`, `integer` as `INTEGER`, `boolean` as
/// `INTEGER` held to 0 and 1, `json` as `TEXT` held to well-formed JSON, and a
/// `required` column `NOT NULL`, the whole `STRICT`. The two checks are the
/// store's spelling of the file's types and not check expressions of the
/// file's. The floor's parse holds every name to the identifier rule, and each
/// is quoted besides.
pub(crate) fn table_statement(table: &DeclaredTable) -> String {
    let single = match &table.key {
        TableKey::One(key) => Some(key.as_str()),
        TableKey::Two(_) => None,
    };
    let mut columns: Vec<String> = table
        .column
        .iter()
        .map(|column| {
            let name = &column.name;
            let mut spelled = format!(
                "\"{name}\" {}",
                match column.column_type {
                    ColumnType::Text | ColumnType::Json => "TEXT",
                    ColumnType::Integer | ColumnType::Boolean => "INTEGER",
                }
            );
            if single == Some(name.as_str()) {
                spelled.push_str(" PRIMARY KEY");
            }
            if column.required {
                spelled.push_str(" NOT NULL");
            }
            match column.column_type {
                ColumnType::Boolean => spelled.push_str(&format!(" CHECK (\"{name}\" IN (0, 1))")),
                ColumnType::Json => spelled.push_str(&format!(" CHECK (json_valid(\"{name}\"))")),
                ColumnType::Text | ColumnType::Integer => {}
            }
            spelled
        })
        .collect();
    if let TableKey::Two([a, b]) = &table.key {
        columns.push(format!("PRIMARY KEY (\"{a}\", \"{b}\")"));
    }
    format!(
        "CREATE TABLE \"{}\" ({}) STRICT",
        table.name,
        columns.join(", ")
    )
}

/// **Whether an engine error is the store's failure and not a refusal of what
/// it was given**: a full store, memory or I/O that failed, a store corrupt,
/// busy, locked, read-only or not opened, or the engine's own malfunction.
/// Every other error is the engine refusing the statement.
pub(crate) fn store_failed(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode;
    matches!(
        e.sqlite_error_code(),
        Some(
            ErrorCode::DiskFull
                | ErrorCode::OutOfMemory
                | ErrorCode::SystemIoFailure
                | ErrorCode::DatabaseCorrupt
                | ErrorCode::NotADatabase
                | ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::ReadOnly
                | ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied
                | ErrorCode::FileLockingProtocolFailed
                | ErrorCode::InternalMalfunction
                | ErrorCode::OperationInterrupted
        )
    )
}

/// Stand every declared table on the connection, in the file's order, each
/// with the search index it carries, after it ([`search::statements`]). A
/// table or an index the engine refuses is the schema's refusal, naming the
/// table, and a store that fails under it is the store's fault.
pub(crate) fn stand_tables(
    connection: &Connection,
    schema: &SchemaFile,
) -> Result<(), SchemaRefusal> {
    for table in &schema.table {
        let refused = |fault: String| SchemaRefusal::Table {
            name: table.name.clone(),
            fault,
        };
        let mut statements = vec![table_statement(table)];
        if let Some(index) = &table.search {
            statements.extend(search::statements(table, index).map_err(refused)?);
        }
        for statement in statements {
            connection.execute_batch(&statement).map_err(|e| {
                if store_failed(&e) {
                    SchemaRefusal::Store {
                        fault: format!("the store failed under table {}: {e}", table.name),
                    }
                } else {
                    refused(e.to_string())
                }
            })?;
        }
    }
    Ok(())
}

/// **The store's tables a named query may read**, across every session the
/// store holds, on the operator's ruling of 2026-12-16 at 18:43 UTC
/// (`weaver-state-Spec` section 3). The standing asks keep the opener's
/// session; `field`, `measurement` and `series` stay closed.
pub(crate) const HISTORY_TABLES: [&str; 4] = ["turn", "event", "message", "part"];

/// **The functions the live connection refuses**, so the proof refuses them
/// too (`weaver-state-Spec` section 3): `load_extension`, which the store's
/// connection never enables, and `rtreecheck`, which reads a table its argument
/// names, so a query calling either would prove and then fail on every call.
const REFUSED_FUNCTIONS: [&str; 2] = ["load_extension", "rtreecheck"];

/// **The query authorizer's judgment of one action**, the proof's, which the
/// `query` ask's run prepares under too (`weaver-state-Spec` sections 3 and
/// 4): a `SELECT`, a function but those the live connection refuses
/// ([`REFUSED_FUNCTIONS`]), a recursive common table expression, and a read
/// of a declared table or a search index by its name ([`search::readable`]),
/// of the history ([`HISTORY_TABLES`]), or of `json_each` and `json_tree`.
/// Every other action is denied, a read of an index's shadow table among
/// them.
fn query_admits(declared: &BTreeSet<String>, action: &AuthAction<'_>) -> bool {
    match action {
        AuthAction::Function { function_name } => !REFUSED_FUNCTIONS.contains(function_name),
        AuthAction::Select | AuthAction::Recursive => true,
        AuthAction::Read { table_name, .. } => {
            declared.contains(*table_name)
                || HISTORY_TABLES.contains(table_name)
                || *table_name == "json_each"
                || *table_name == "json_tree"
        }
        _ => false,
    }
}

/// **A run's judgment of one action**: the proof's ([`query_admits`]), widened
/// for the run alone by what the engine's FTS5 module itself asks where the
/// laid schema declares a search index (`weaver-state-Spec` section 4): a
/// read of an index's own shadow tables (`module`, [`search::module_tables`])
/// and `PRAGMA data_version` with no value, its read form. The run prepares
/// only a statement the proof passed, which holds no pragma and names no
/// shadow table, so the widening reaches the module's statements alone.
fn run_admits(
    declared: &BTreeSet<String>,
    module: &BTreeSet<String>,
    action: &AuthAction<'_>,
) -> bool {
    query_admits(declared, action)
        || match action {
            AuthAction::Read { table_name, .. } => module.contains(*table_name),
            AuthAction::Pragma {
                pragma_name,
                pragma_value: None,
            } => !module.is_empty() && *pragma_name == search::MODULE_PRAGMA,
            _ => false,
        }
}

/// **Prove every named query**, per `weaver-state-Spec` section 3, on a
/// scratch connection standing the schema and never the live one, so a proof
/// touches no holdings. The scratch is a fresh store's, holding the store's
/// own tables beside the declared ones as the live connection does, so the
/// authorizer, and not a missing table, is what refuses a read of `field`,
/// `measurement` or `series` and admits the history, `turn`, `event`,
/// `message` and `part` ([`HISTORY_TABLES`]). Answers the proven queries in
/// the file's order, or the first that does not prove.
pub(crate) fn prove_queries(
    scratch: &Connection,
    schema: &SchemaFile,
) -> Result<Vec<ProvenQuery>, SchemaRefusal> {
    stand_tables(scratch, schema)?;
    let declared = search::readable(schema);
    let bare = Bare::stand(schema)?;
    // What the authorizer denied while a statement prepared, cleared before
    // each query: the hook outlives no proof, and only this function reads it.
    let denied: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hook_denied = Arc::clone(&denied);
    // **The tables each statement reads**, from the `SQLITE_READ` actions the
    // authorizer allows as it prepares, which name every table read in every
    // arm, subquery and common table expression, a column named or not
    // (`weaver-state-Spec` section 3). Cleared before each query.
    let read: Arc<Mutex<BTreeSet<String>>> = Arc::new(Mutex::new(BTreeSet::new()));
    let hook_read = Arc::clone(&read);
    let hook_declared = declared.clone();
    scratch.authorizer(Some(move |context: AuthContext<'_>| {
        let allowed = query_admits(&hook_declared, &context.action);
        // **A named query alone reads the store's history across every
        // session**, on the operator's ruling of 2026-12-16 at 18:43 UTC:
        // `turn`, `event`, `message` and `part`, and no other store table
        // (`weaver-state-Spec` section 3). The tables read are recorded for
        // the mark.
        if let AuthAction::Read { table_name, .. } = context.action
            && (hook_declared.contains(table_name) || HISTORY_TABLES.contains(&table_name))
            && let Ok(mut held) = hook_read.lock()
        {
            held.insert(table_name.to_string());
        }
        if allowed {
            Authorization::Allow
        } else {
            if let Ok(mut held) = hook_denied.lock() {
                held.push(format!("{:?}", context.action));
            }
            Authorization::Deny
        }
    }));
    let marked = marked_tables(schema);
    let mut proven = Vec::with_capacity(schema.query.len());
    for query in &schema.query {
        if let Ok(mut held) = denied.lock() {
            held.clear();
        }
        if let Ok(mut held) = read.lock() {
            held.clear();
        }
        let refused = |fault: String| SchemaRefusal::Query {
            name: query.name.clone(),
            fault,
        };
        let statement = match scratch.prepare(&query.sql) {
            Ok(statement) => statement,
            Err(e) if store_failed(&e) => {
                return Err(SchemaRefusal::Store {
                    fault: format!("the store failed under query {}: {e}", query.name),
                });
            }
            Err(e) => {
                let held = denied.lock().map(|held| held.clone()).unwrap_or_default();
                return Err(refused(if held.is_empty() {
                    format!("it does not prepare as one statement: {e}")
                } else {
                    format!(
                        "it takes an action or a read the proof denies: {}",
                        held.join(", ")
                    )
                }));
            }
        };
        let mut judged = judge_statement(schema, query, &statement).map_err(refused)?;
        // **The second judge**: the engine asks the authorizer nothing about a
        // column a `USING` or `NATURAL` join matches, so the statement is
        // prepared again where no table but the readable ones stands, and the
        // tables its program opens there are read as the authorizer's are.
        let opened = bare.opens(&query.sql).map_err(|e| match e {
            InsertFault::Store(e) => SchemaRefusal::Store {
                fault: format!("the store failed under query {}: {e}", query.name),
            },
            InsertFault::Refused(why) => refused(why),
        })?;
        if let Some(closed) = opened
            .iter()
            .find(|name| !declared.contains(*name) && !HISTORY_TABLES.contains(&name.as_str()))
        {
            return Err(refused(format!(
                "it opens {closed}, which the proof denies"
            )));
        }
        let mut reads = read.lock().map(|held| held.clone()).unwrap_or_default();
        reads.extend(opened);
        judged.reads_appended = reads.intersection(&marked).cloned().collect();
        judged.reads_part = reads.contains("part");
        // **A query that reads a table taking appends or rules selects its
        // `origin`**: one of its result columns originates from that table's
        // `origin` column, for each such table it reads (`weaver-state-Spec`
        // section 3).
        for table in &judged.reads_appended {
            let selects = (0..statement.column_count()).any(|index| {
                statement.column_metadata(index).ok().flatten().is_some_and(
                    |(_, origin_table, column, ..)| {
                        origin_table.to_bytes() == table.as_bytes()
                            && column.to_bytes() == b"origin"
                    },
                )
            });
            if !selects {
                return Err(refused(format!(
                    "it reads {table}, which takes appends, writes or rules, and selects no column of its origin"
                )));
            }
        }
        proven.push(judged);
    }
    Ok(proven)
}

/// **A store holding the tables a named query may read and no other**
/// (`weaver-state-Spec` section 3): the history, and the declared tables that
/// are not hidden, each with its search index. A statement that names any
/// other table does not prepare on it, one the engine itself holds among them.
struct Bare(Connection);

impl Bare {
    fn stand(schema: &SchemaFile) -> Result<Bare, SchemaRefusal> {
        let fault = |e: String| SchemaRefusal::Store {
            fault: format!("the proof's second store does not stand: {e}"),
        };
        let connection = super::Sqlite::stand()
            .map_err(|e| fault(format!("{e:?}")))?
            .connection;
        connection
            .execute_batch("DROP TABLE field; DROP TABLE measurement; DROP TABLE series;")
            .map_err(|e| fault(e.to_string()))?;
        let mut readable = schema.clone();
        readable
            .table
            .retain(|table| schema.access(&table.name).reads());
        stand_tables(&connection, &readable)?;
        // **The engine's own tables**: a module such as `dbstat` stands as a
        // table under its name with nothing declared, and `pragma_<name>` does
        // for each pragma. `VOpen` names no page, so a view that cannot be read
        // takes each name here, and a statement naming one does not prepare. A
        // readable table of that name stands first and keeps it.
        for name in Self::module_names(&connection).map_err(|e| fault(e.to_string()))? {
            connection
                .execute_batch(&format!(
                    "CREATE VIEW IF NOT EXISTS \"{name}\" AS SELECT 1 FROM \"no table a query reads\""
                ))
                .map_err(|e| fault(e.to_string()))?;
        }
        Ok(Bare(connection))
    }

    /// Every name the engine answers as a table with none declared, but the two
    /// a query may read, `json_each` and `json_tree`.
    fn module_names(connection: &Connection) -> rusqlite::Result<Vec<String>> {
        let listed = |pragma: &str, prefix: &str| -> rusqlite::Result<Vec<String>> {
            connection
                .prepare(pragma)?
                .query_map([], |row| {
                    Ok(format!("{prefix}{}", row.get::<_, String>(0)?))
                })?
                .collect()
        };
        let mut names = listed("PRAGMA module_list", "")?;
        names.extend(listed("PRAGMA pragma_list", "pragma_")?);
        names.retain(|name| name != "json_each" && name != "json_tree");
        Ok(names)
    }

    /// The tables the statement's program opens, by the root pages its
    /// `OpenRead` steps name, the engine's own catalog among them. A page of
    /// another database than the store's is no table's a query may read.
    fn opens(&self, sql: &str) -> Result<BTreeSet<String>, InsertFault> {
        let judged = |e: rusqlite::Error| {
            if store_failed(&e) {
                InsertFault::Store(e)
            } else {
                InsertFault::Refused(format!("it names what no query may read: {e}"))
            }
        };
        // A statement may begin with empty ones, which `EXPLAIN` may not.
        let sql = sql.trim_start_matches(|c: char| c == ';' || c.is_ascii_whitespace());
        // The program is listed and never run, so no parameter needs a value.
        let list = || -> rusqlite::Result<Vec<(i64, i64)>> {
            let mut program = self.0.prepare(&format!("EXPLAIN {sql}"))?;
            let mut steps = program.raw_query();
            let mut pages = Vec::new();
            while let Some(step) = steps.next()? {
                let opcode: String = step.get("opcode")?;
                if matches!(opcode.as_str(), "OpenRead" | "OpenWrite" | "ReopenIdx") {
                    pages.push((step.get("p3")?, step.get("p2")?));
                }
            }
            Ok(pages)
        };
        let pages = list().map_err(judged)?;
        pages
            .into_iter()
            .map(|(database, page)| {
                if database != 0 {
                    return Ok("another database".to_string());
                }
                if page == 1 {
                    return Ok("sqlite_schema".to_string());
                }
                self.0
                    .query_row(
                        "SELECT tbl_name FROM sqlite_schema WHERE rootpage = ?1",
                        [page],
                        |row| row.get(0),
                    )
                    .map_err(judged)
            })
            .collect()
    }
}

/// **The rows of `queries` proved**, per `weaver-state-Spec` section 3
/// (`state-management-spec-15` VB-QUERIES): the rows read from the live
/// tables in key order, each judged by the floor's rule for a row
/// ([`weaver_types::row_queries`]), and its text proved as a named query of the
/// schema is, by the same function, on a scratch store and never the live one.
/// So a row can do nothing a query of the schema cannot. Answers the proven
/// queries, each with the sha256 of its text, or the first row refused: the
/// floor's rule judges every row before any is proved.
pub(crate) fn prove_rows(
    live: &Connection,
    scratch: &Connection,
    schema: &SchemaFile,
) -> Result<Vec<(ProvenQuery, String)>, RowRefused> {
    let store = |e: rusqlite::Error| RowRefused {
        name: weaver_types::QUERIES_TABLE.into(),
        fault: format!("the store failed under the rows: {e}"),
    };
    let rows = query_rows(live).map_err(store)?;
    let named = |index: usize| {
        rows.get(index)
            .and_then(|row| row.get("name"))
            .and_then(serde_json::Value::as_str)
            .filter(|name| weaver_types::is_identifier(name))
            .map_or_else(|| format!("row.{index}"), str::to_string)
    };
    let read = weaver_types::row_queries(schema, &rows).map_err(|refused| RowRefused {
        name: refused.row.map_or_else(|| "row".into(), named),
        fault: format!(
            "{}{}",
            refused.check.wire_name(),
            refused
                .check
                .column()
                .map(|column| format!(" {column}"))
                .unwrap_or_default()
        ),
    })?;
    let mut standing = schema.clone();
    standing.query = read.iter().map(|row| row.query.clone()).collect();
    let proven = prove_queries(scratch, &standing).map_err(|refusal| match refusal {
        SchemaRefusal::Query { name, fault } => RowRefused { name, fault },
        other => RowRefused {
            name: weaver_types::QUERIES_TABLE.into(),
            fault: format!("the proof's store does not stand: {other:?}"),
        },
    })?;
    Ok(proven
        .into_iter()
        .zip(read)
        .map(|(mut proven, row)| {
            proven.most_rows = Some(row.most_rows);
            proven.frame = row.frame;
            let digest = sha256_hex(&proven.sql);
            (proven, digest)
        })
        .collect())
}

/// The sha256 of a text's bytes, in lowercase hexadecimal.
pub(crate) fn sha256_hex(text: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The rows of `queries` in key order, each an object of its columns as an
/// install spells them: a `json` column's value read, a `boolean` as one. A
/// value that does not read as its column's type is `null`, which the floor's
/// rule refuses.
fn query_rows(connection: &Connection) -> Result<Vec<weaver_types::TableRow>, rusqlite::Error> {
    let Some(table) = weaver_types::fixed_table(weaver_types::QUERIES_TABLE) else {
        return Ok(Vec::new());
    };
    let columns: Vec<String> = table
        .column
        .iter()
        .map(|c| format!("\"{}\"", c.name))
        .collect();
    let mut statement = connection.prepare(&format!(
        "SELECT {} FROM \"{}\" ORDER BY \"name\"",
        columns.join(", "),
        table.name
    ))?;
    let rows = statement.query_map([], |row| {
        let mut read = weaver_types::TableRow::new();
        for (index, column) in table.column.iter().enumerate() {
            let value = match (column.column_type, row.get_ref(index)?) {
                (ColumnType::Text, rusqlite::types::ValueRef::Text(text)) => {
                    std::str::from_utf8(text).ok().map(serde_json::Value::from)
                }
                (ColumnType::Json, rusqlite::types::ValueRef::Text(text)) => {
                    serde_json::from_slice(text).ok()
                }
                (ColumnType::Integer, rusqlite::types::ValueRef::Integer(number)) => {
                    Some(number.into())
                }
                (ColumnType::Boolean, rusqlite::types::ValueRef::Integer(flag)) => {
                    Some((flag != 0).into())
                }
                _ => None,
            };
            read.insert(
                column.name.to_string(),
                value.unwrap_or(serde_json::Value::Null),
            );
        }
        Ok(read)
    })?;
    rows.collect()
}

/// **Prove every named append**, per `weaver-state-Spec` section 3
/// (`state-management-spec-15` VB-APPEND), on the scratch connection the
/// queries were proved on, after them. The member builds each one's statement
/// from the file's bindings and nothing else ([`insert_statement`]), and
/// proves it writes that one table alone ([`prove_insert`]). Before it
/// prepares, it refuses an append whose table is one of the nine or no
/// declared table, whose key is no one `integer` column or is bound, or whose
/// table carries no required `text` `origin` column bound to the input
/// `origin`, as the backstop to the parse. Answers the proven appends in the
/// file's order, or the first that does not prove.
pub(crate) fn prove_appends(
    scratch: &Connection,
    schema: &SchemaFile,
) -> Result<Vec<ProvenAppend>, SchemaRefusal> {
    let mut proven = Vec::with_capacity(schema.append.len());
    for append in &schema.append {
        let refused = |fault: String| SchemaRefusal::Append {
            name: append.name.clone(),
            fault,
        };
        let statement = append_statement(schema, append).map_err(refused)?;
        match prove_insert(scratch, &append.table, &statement) {
            Ok(()) => {}
            Err(InsertFault::Store(e)) => {
                return Err(SchemaRefusal::Store {
                    fault: format!("the store failed under append {}: {e}", append.name),
                });
            }
            Err(InsertFault::Refused(why)) => return Err(refused(why)),
        }
        proven.push(ProvenAppend {
            name: append.name.clone(),
            table: append.table.clone(),
            columns: append.binding.iter().map(|b| b.column.clone()).collect(),
            sql: statement,
        });
    }
    Ok(proven)
}

/// Why a member-built insert did not prove: the store failed under it, or the
/// statement is refused, which the caller names by its append or its rule.
pub(crate) enum InsertFault {
    Store(rusqlite::Error),
    Refused(String),
}

/// **Prove one insert the member built**, an append's or a rule's: prepared on
/// the scratch connection under an authorizer that allows `SQLITE_INSERT` of
/// `table` and no other action, removed after.
fn prove_insert(scratch: &Connection, table: &str, statement: &str) -> Result<(), InsertFault> {
    let table = table.to_string();
    prove_statement(
        scratch,
        statement,
        move |action| matches!(action, AuthAction::Insert { table_name } if *table_name == table),
    )
}

/// **Prove one statement the member built**: prepared on the scratch
/// connection under an authorizer that allows the actions `admits` names and
/// no other, removed after.
fn prove_statement(
    scratch: &Connection,
    statement: &str,
    admits: impl Fn(&AuthAction<'_>) -> bool + Send + 'static,
) -> Result<(), InsertFault> {
    let denied: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hook_denied = Arc::clone(&denied);
    scratch.authorizer(Some(move |context: AuthContext<'_>| {
        if admits(&context.action) {
            Authorization::Allow
        } else {
            if let Ok(mut held) = hook_denied.lock() {
                held.push(format!("{:?}", context.action));
            }
            Authorization::Deny
        }
    }));
    let prepared = scratch.prepare(statement).map(|_| ());
    scratch.authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
    prepared.map_err(|e| {
        if store_failed(&e) {
            return InsertFault::Store(e);
        }
        let held = denied.lock().map(|held| held.clone()).unwrap_or_default();
        InsertFault::Refused(if held.is_empty() {
            format!("its statement does not prepare: {e}")
        } else {
            format!(
                "its statement takes an action the proof denies: {}",
                held.join(", ")
            )
        })
    })
}

/// **Prove every prepared write**, per `weaver-state-Spec` section 3, after
/// the named appends and on the same scratch connection. The member builds
/// each one's statement from the file's `does`, `table` and `takes` and
/// nothing else, and prepares it under an authorizer that allows that action
/// on that one table: an add its `INSERT`, a change its `UPDATE` of the
/// columns it sets, a remove its `DELETE`, the two reading the key's columns
/// and no other. A change and a remove name the whole key, so each reaches one
/// row at most, and none carries a conflict clause. Before it prepares, it
/// refuses a write whose table is a fixed one, is not declared, carries a
/// search index, takes no such write by its `access`, or does not fit it, as
/// the backstop to the parse.
pub(crate) fn prove_writes(
    scratch: &Connection,
    schema: &SchemaFile,
) -> Result<Vec<ProvenWrite>, SchemaRefusal> {
    let mut proven = Vec::with_capacity(schema.write.len());
    for write in &schema.write {
        let refused = |fault: String| SchemaRefusal::Write {
            name: write.name.clone(),
            fault,
        };
        let built = write_statement(schema, write).map_err(refused)?;
        let allowed = built.clone();
        let admits = move |action: &AuthAction<'_>| allowed.admits(action);
        match prove_statement(scratch, &built.sql, admits) {
            Ok(()) => {}
            Err(InsertFault::Store(e)) => {
                return Err(SchemaRefusal::Store {
                    fault: format!("the store failed under write {}: {e}", write.name),
                });
            }
            Err(InsertFault::Refused(why)) => return Err(refused(why)),
        }
        proven.push(ProvenWrite {
            name: write.name.clone(),
            does: write.does,
            table: built.table,
            columns: built.binds,
            sql: built.sql,
        });
    }
    Ok(proven)
}

/// One prepared write's statement and what its proof allows.
#[derive(Clone)]
struct WriteStatement {
    does: WriteAction,
    table: String,
    /// The table's key's columns.
    key: Vec<String>,
    /// The columns a change sets.
    sets: Vec<String>,
    /// Every column the statement binds, each by its own name.
    binds: Vec<String>,
    sql: String,
}

impl WriteStatement {
    /// The one action the statement is for, on its one table: a change sets
    /// the columns it names, and a change and a remove read the key's.
    fn admits(&self, action: &AuthAction<'_>) -> bool {
        match action {
            AuthAction::Insert { table_name } => {
                self.does == WriteAction::Add && *table_name == self.table
            }
            AuthAction::Update {
                table_name,
                column_name,
            } => *table_name == self.table && self.sets.iter().any(|c| c == column_name),
            AuthAction::Delete { table_name } => {
                self.does == WriteAction::Remove && *table_name == self.table
            }
            AuthAction::Read {
                table_name,
                column_name,
            } => {
                self.does != WriteAction::Add
                    && *table_name == self.table
                    && self.key.iter().any(|c| c == column_name)
            }
            _ => false,
        }
    }
}

/// One write's statement, or why the write is refused before any statement is
/// prepared.
fn write_statement(schema: &SchemaFile, write: &NamedWrite) -> Result<WriteStatement, String> {
    if weaver_types::fixed_table(&write.table).is_some() {
        return Err(format!("its table {} is a fixed one", write.table));
    }
    let Some(table) = schema.table.iter().find(|t| t.name == write.table) else {
        return Err(format!("its table {} is not declared", write.table));
    };
    if table.search.is_some() {
        return Err(format!("{} carries a search index", table.name));
    }
    if !write.admitted(schema.access(&table.name)) {
        return Err(format!("{}'s access takes no such write", table.name));
    }
    match write.fault(table) {
        None => {}
        Some(WriteFault::Table) => {
            return Err(format!(
                "{} lacks one of the columns the harness fills",
                table.name
            ));
        }
        Some(WriteFault::Takes) => {
            return Err("it does not take what its action needs".into());
        }
    }
    let mut named = BTreeSet::new();
    for column in &write.takes {
        if !named.insert(column) {
            return Err(format!("it takes {column} twice"));
        }
        if WRITE_FILLED_COLUMNS.contains(&column.as_str())
            || !table.column.iter().any(|c| &c.name == column)
        {
            return Err(format!("it takes {column}, no column a write takes"));
        }
    }
    let key = table.key.columns().to_vec();
    let filled = WRITE_FILLED_COLUMNS.iter().map(|c| (*c).to_string());
    let name = &table.name;
    let row: Vec<String> = key.iter().map(|c| format!("\"{c}\" = :{c}")).collect();
    let row = row.join(" AND ");
    let (sets, binds, sql) = match write.does {
        WriteAction::Add => {
            let binds: Vec<String> = write.takes.iter().cloned().chain(filled).collect();
            let columns: Vec<&str> = binds.iter().map(String::as_str).collect();
            let sql = insert_statement(name, &columns);
            (Vec::new(), binds, sql)
        }
        WriteAction::Change => {
            let taken = write.takes.iter().filter(|c| !key.contains(c)).cloned();
            let sets: Vec<String> = taken.chain(filled).collect();
            let set: Vec<String> = sets.iter().map(|c| format!("\"{c}\" = :{c}")).collect();
            let sql = format!("UPDATE \"{name}\" SET {} WHERE {row}", set.join(", "));
            let binds = key.iter().chain(&sets).cloned().collect();
            (sets, binds, sql)
        }
        WriteAction::Remove => {
            let sql = format!("DELETE FROM \"{name}\" WHERE {row}");
            (Vec::new(), key.clone(), sql)
        }
    };
    Ok(WriteStatement {
        does: write.does,
        table: name.clone(),
        key,
        sets,
        binds,
        sql,
    })
}

/// **The one insert the member builds**, `INSERT INTO "<table>" ("<c1>", ...)
/// VALUES (:c1, ...)`, with no conflict clause: each column's parameter is its
/// name, in the order given.
fn insert_statement(table: &str, columns: &[&str]) -> String {
    let names: Vec<String> = columns.iter().map(|c| format!("\"{c}\"")).collect();
    let parameters: Vec<String> = columns.iter().map(|c| format!(":{c}")).collect();
    format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({})",
        names.join(", "),
        parameters.join(", ")
    )
}

/// A table's key where it is one `integer` column, which the store assigns.
fn integer_key(table: &DeclaredTable) -> Option<&str> {
    match &table.key {
        TableKey::One(key) => table
            .column
            .iter()
            .any(|c| &c.name == key && c.column_type == ColumnType::Integer)
            .then_some(key.as_str()),
        TableKey::Two(_) => None,
    }
}

/// One append's statement, built from its bindings, or why the append is
/// refused before any statement is prepared.
fn append_statement(schema: &SchemaFile, append: &NamedAppend) -> Result<String, String> {
    if weaver_types::fixed_table(&append.table).is_some() {
        return Err(format!("its table {} is one of the nine", append.table));
    }
    let Some(table) = schema.table.iter().find(|t| t.name == append.table) else {
        return Err(format!("its table {} is not declared", append.table));
    };
    if !schema.access(&table.name).adds() {
        return Err(format!("{}'s access takes no row", table.name));
    }
    let Some(key) = integer_key(table) else {
        return Err(format!("{}'s key is not one integer column", table.name));
    };
    if append.binding.iter().any(|b| b.column == key) {
        return Err(format!("it binds {key}, the key the store assigns"));
    }
    let origin_column = table
        .column
        .iter()
        .any(|c| c.name == "origin" && c.column_type == ColumnType::Text && c.required);
    let origin_bound = append
        .binding
        .iter()
        .any(|b| b.column == "origin" && b.input == AppendInput::Origin);
    if !origin_column || !origin_bound {
        return Err(format!(
            "{} carries no required text origin column bound to the input origin",
            table.name
        ));
    }
    let mut bound = BTreeSet::new();
    if let Some(twice) = append.binding.iter().find(|b| !bound.insert(&b.column)) {
        return Err(format!("it binds {} twice", twice.column));
    }
    let columns: Vec<&str> = append.binding.iter().map(|b| b.column.as_str()).collect();
    Ok(insert_statement(&table.name, &columns))
}

/// **Land one append's row, inside the caller's transaction**, per
/// `weaver-state-Spec` section 4: each bound column's parameter from the
/// record's `values` by the column's name, a string as text and an absent or
/// `null` value as `NULL`. A `values` that is no object, holds a member no
/// binding fills or a value that is no string is the record's shape fault,
/// and a row the table refuses fails the statement. Answers the origin the
/// row holds, for the mark.
pub(crate) fn land_append(
    transaction: &rusqlite::Transaction<'_>,
    append: &ProvenAppend,
    values: &str,
) -> Result<Option<String>, RowsFault> {
    let text = values;
    let values: BTreeMap<String, serde_json::Value> = serde_json::from_str(text)
        .map_err(|e| RowsFault::Shape(format!("its values are not one object: {e}")))?;
    if members_written(text) != values.len() {
        return Err(RowsFault::Shape("its values name one member twice".into()));
    }
    if let Some(extra) = values.keys().find(|key| !append.columns.contains(key)) {
        return Err(RowsFault::Shape(format!(
            "its values name {extra}, which {} binds no input to",
            append.name
        )));
    }
    let mut bound = Vec::with_capacity(append.columns.len());
    for column in &append.columns {
        bound.push(match values.get(column) {
            None | Some(serde_json::Value::Null) => rusqlite::types::Value::Null,
            Some(serde_json::Value::String(text)) => rusqlite::types::Value::Text(text.clone()),
            Some(_) => {
                return Err(RowsFault::Shape(format!(
                    "its value for {column} is not a string"
                )));
            }
        });
    }
    let mut statement = transaction
        .prepare_cached(&append.sql)
        .map_err(RowsFault::Engine)?;
    // Each value is bound by its column's name, so no order is assumed
    // between the statement and the bindings.
    for (column, value) in append.columns.iter().zip(bound) {
        let index = statement
            .parameter_index(&format!(":{column}"))
            .map_err(RowsFault::Engine)?
            .ok_or_else(|| RowsFault::Shape(format!("{} binds no {column}", append.name)))?;
        statement
            .raw_bind_parameter(index, value)
            .map_err(RowsFault::Engine)?;
    }
    statement.raw_execute().map_err(RowsFault::Engine)?;
    Ok(values
        .get("origin")
        .and_then(|origin| origin.as_str())
        .map(str::to_string))
}

/// **The count of an object's top-level members as written**, on text that
/// already parsed as one object: serde's map keeps the last of a member named
/// twice, so a count above the map's length is a member named twice. Commas
/// outside every string and at the object's own depth separate its members.
fn members_written(object: &str) -> usize {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    let (mut commas, mut any) = (0usize, false);
    for c in object.chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                any |= depth == 1;
            }
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 1 => commas += 1,
            _ => {}
        }
    }
    if any { commas + 1 } else { 0 }
}

/// **Each table taking appends or rules' least trusted origin**, read from the rows it
/// holds (`weaver-state-Spec` section 4): its place in the order of trust, or
/// none where the table holds no row. Read at open and after a restore stands
/// its rows.
pub(crate) fn read_marks(
    connection: &Connection,
    tables: &BTreeSet<String>,
) -> Result<BTreeMap<String, usize>, rusqlite::Error> {
    let mut marks = BTreeMap::new();
    for table in tables {
        let mut statement =
            connection.prepare(&format!("SELECT DISTINCT \"origin\" FROM \"{table}\""))?;
        let origins = statement.query_map([], |row| row.get::<_, Option<String>>(0))?;
        for origin in origins {
            let rank = origin_rank(origin?.as_deref().unwrap_or(""));
            marks
                .entry(table.clone())
                .and_modify(|held: &mut usize| *held = (*held).min(rank))
                .or_insert(rank);
        }
    }
    Ok(marks)
}

/// **The `tables` ask's value spelled**, per `weaver-state-Spec` section 4:
/// one member for each of the nine the laid schema declares, in the nine's
/// order, each row an object of its columns by name in the table's order, a
/// null column left out, an `integer` or `boolean` column as its integer, a
/// `text` column as a JSON string in its shortest spelling and a `json`
/// column's value spliced raw, and each table's rows in its key's order.
/// `None` where the spelling passes [`TABLES_ANSWER_BOUND`].
pub(crate) fn tables_spelling(
    connection: &Connection,
    declared: &BTreeMap<String, DeclaredTable>,
) -> Result<Option<String>, rusqlite::Error> {
    let mut out = String::from("{");
    let mut first_table = true;
    for fixed in weaver_types::FIXED_TABLES {
        let Some(table) = declared.get(fixed.name) else {
            continue;
        };
        if !first_table {
            out.push(',');
        }
        first_table = false;
        out.push_str(&serde_json::to_string(&table.name).unwrap_or_default());
        out.push_str(":[");
        let columns: Vec<String> = table
            .column
            .iter()
            .map(|c| format!("\"{}\"", c.name))
            .collect();
        let order: Vec<String> = table
            .key
            .columns()
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect();
        let mut statement = connection.prepare(&format!(
            "SELECT {} FROM \"{}\" ORDER BY {}",
            columns.join(", "),
            table.name,
            order.join(", ")
        ))?;
        let mut rows = statement.query([])?;
        let mut first_row = true;
        while let Some(row) = rows.next()? {
            if !first_row {
                out.push(',');
            }
            first_row = false;
            out.push('{');
            let mut first_column = true;
            for (index, column) in table.column.iter().enumerate() {
                let spelled = match row.get_ref(index)? {
                    rusqlite::types::ValueRef::Null => continue,
                    rusqlite::types::ValueRef::Integer(i) => i.to_string(),
                    rusqlite::types::ValueRef::Real(r) => r.to_string(),
                    rusqlite::types::ValueRef::Text(text)
                    | rusqlite::types::ValueRef::Blob(text) => {
                        let text = String::from_utf8_lossy(text);
                        if column.column_type == ColumnType::Json {
                            text.into_owned()
                        } else {
                            serde_json::to_string(&text).unwrap_or_default()
                        }
                    }
                };
                if !first_column {
                    out.push(',');
                }
                first_column = false;
                out.push_str(&serde_json::to_string(&column.name).unwrap_or_default());
                out.push(':');
                out.push_str(&spelled);
            }
            out.push('}');
            if out.len() > TABLES_ANSWER_BOUND {
                return Ok(None);
            }
        }
        out.push(']');
    }
    out.push('}');
    Ok((out.len() <= TABLES_ANSWER_BOUND).then_some(out))
}

/// The proof's judgments of one prepared statement past the authorizer: it
/// answers columns, it writes nothing, it is no `EXPLAIN`, its parameters are
/// exactly the declared ones, each spelled `:name`, and each result column's
/// origin is read for the `json` mark.
fn judge_statement(
    schema: &SchemaFile,
    query: &NamedQuery,
    statement: &rusqlite::Statement<'_>,
) -> Result<ProvenQuery, String> {
    // A text holding no statement, only a comment or a semicolon, prepares
    // to no statement at all, whose SQL text the engine answers as none; it
    // is not exactly one statement. A statement that answers no column is
    // left to the guards below, so the authorizer alone refuses an `ATTACH`
    // or a `BEGIN`, as `weaver-state-Spec` section 3 holds.
    if statement.expanded_sql().is_none() {
        return Err("it does not prepare as exactly one statement: it holds none".into());
    }
    if !statement.readonly() {
        return Err("it writes".into());
    }
    if statement.is_explain() != 0 {
        return Err("it is an EXPLAIN".into());
    }
    let typed: BTreeMap<String, ParameterType> = query
        .parameters
        .iter()
        .map(|parameter| (format!(":{}", parameter.name), parameter.parameter_type))
        .collect();
    let declared: BTreeSet<String> = typed.keys().cloned().collect();
    let mut named = BTreeSet::new();
    for index in 1..=statement.parameter_count() {
        match statement.parameter_name(index) {
            Some(name) if name.starts_with(':') => {
                named.insert(name.to_string());
            }
            Some(name) => return Err(format!("its parameter {name} is not spelled :name")),
            None => return Err(format!("its parameter {index} is anonymous")),
        }
    }
    if named != declared {
        let undeclared: Vec<&String> = named.difference(&declared).collect();
        let unused: Vec<&String> = declared.difference(&named).collect();
        return Err(format!(
            "its parameters are not the declared ones: {undeclared:?} not declared, {unused:?} not named"
        ));
    }
    let mut json_columns = Vec::with_capacity(statement.column_count());
    for index in 0..statement.column_count() {
        // The driver reads the origin's metadata as a real table's column,
        // which a table-valued function's column, `json_each.value` among
        // them, is not: its error names a column no declared table holds,
        // so it is no declared `json` column, and is left unmarked.
        let origin = statement.column_metadata(index).ok().flatten();
        let is_json = origin.is_some_and(|(_, table, column, ..)| {
            schema.table.iter().any(|declared| {
                declared.name.as_bytes() == table.to_bytes()
                    && declared.column.iter().any(|c| {
                        c.name.as_bytes() == column.to_bytes() && c.column_type == ColumnType::Json
                    })
            })
        });
        json_columns.push(is_json);
    }
    Ok(ProvenQuery {
        name: query.name.clone(),
        sql: query.sql.clone(),
        parameters: typed.keys().cloned().collect(),
        types: typed.values().copied().collect(),
        json_columns,
        reads_appended: Vec::new(),
        reads_part: false,
        most_rows: None,
        frame: None,
    })
}

/// **How a table's rows are spelled in one Install state entry**: an array of
/// objects, each holding exactly the table's columns by name, a column absent
/// read as null. The operator's ruling of 2026-12-11 sends each table as one
/// entry, and that of 2026-12-14 a table too large for one as parts, each
/// part an entry spelled the same way, whose rows join the rows the parts
/// before it landed (`weaver-state-Spec` section 3). On the operator's pick
/// of 2026-12-15 a split table's first part, and only it, spells its rows as
/// the `rows` of an object that states the count beside them, which admin
/// judged before any lock, so `first` takes the count and a later part
/// stating one is refused. Answers each row's values in the table's column
/// order, or why the entry is not rows of the table.
pub(crate) fn entry_rows<'a>(
    table: &DeclaredTable,
    first: bool,
    value: &'a str,
) -> Result<Vec<Vec<Option<&'a RawValue>>>, String> {
    let spelled = weaver_types::part_spelling(value)
        .map_err(|why| format!("the entry for {} {why}", table.name))?;
    if spelled.parts.is_some() && !first {
        return Err(format!(
            "a part of {} after the first states a count",
            table.name
        ));
    }
    let rows: Vec<BTreeMap<String, &'a RawValue>> =
        serde_json::from_str(spelled.rows).map_err(|e| {
            format!(
                "the entry for {} is not an array of objects: {e}",
                table.name
            )
        })?;
    rows.into_iter()
        .enumerate()
        .map(|(index, mut row)| {
            let values: Vec<Option<&'a RawValue>> = table
                .column
                .iter()
                .map(|column| row.remove(&column.name))
                .collect();
            if let Some(extra) = row.keys().next() {
                return Err(format!(
                    "row {index} of {} names {extra}, which is not its column",
                    table.name
                ));
            }
            // An `integer` or `boolean` key is the table's rowid, which the
            // engine assigns where none is bound, past `NOT NULL`: a row
            // holding no key is refused here, before the insert. The rowid
            // takes an integer alone, and the engine answers any other value
            // with a type mismatch, no constraint's refusal: a key that is
            // not a JSON integer, or for a `boolean` key not a JSON boolean
            // or integer, is refused here too.
            // A key of two columns is no rowid, and each of its columns is
            // judged the same way.
            for keyed in table.key.columns() {
                let key = table
                    .column
                    .iter()
                    .zip(&values)
                    .find(|(column, _)| &column.name == keyed)
                    .and_then(|(column, raw)| raw.map(|raw| (column.column_type, raw)));
                let Some((key_type, raw)) = key.filter(|(_, raw)| raw.get().trim() != "null")
                else {
                    return Err(format!("row {index} of {} holds no key", table.name));
                };
                let key_value: serde_json::Value =
                    serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
                let fits = match key_type {
                    ColumnType::Integer => key_value.as_i64().is_some(),
                    ColumnType::Boolean => key_value.is_boolean() || key_value.as_i64().is_some(),
                    ColumnType::Text | ColumnType::Json => true,
                };
                if !fits {
                    return Err(format!(
                        "row {index} of {} holds a key that is not its column's type",
                        table.name
                    ));
                }
            }
            Ok(values)
        })
        .collect()
}

/// **Land one entry's rows in its table, inside the caller's transaction**,
/// per `weaver-state-Spec` section 3: each value by its JSON type, a `json`
/// column's as its spelling, so the table's own types and checks are the
/// floor under admin's judgment. A row the table refuses fails the
/// statement, and the caller's transaction rolls back whole. An entry that
/// is not rows of its table answers its shape's fault, and a statement that
/// fails answers the engine's error, so the caller tells a refusal from a
/// store that failed.
pub(crate) fn land_rows(
    transaction: &rusqlite::Transaction<'_>,
    table: &DeclaredTable,
    first: bool,
    value: &str,
) -> Result<(), RowsFault> {
    let rows = entry_rows(table, first, value).map_err(RowsFault::Shape)?;
    let names: Vec<String> = table
        .column
        .iter()
        .map(|c| format!("\"{}\"", c.name))
        .collect();
    let marks: Vec<String> = (1..=table.column.len()).map(|n| format!("?{n}")).collect();
    let mut insert = transaction
        .prepare(&format!(
            "INSERT INTO \"{}\" ({}) VALUES ({})",
            table.name,
            names.join(", "),
            marks.join(", ")
        ))
        .map_err(RowsFault::Engine)?;
    for row in rows {
        let values: Vec<rusqlite::types::Value> = table
            .column
            .iter()
            .zip(row)
            .map(|(column, raw)| bound(column.column_type, raw))
            .collect::<Result<_, _>>()
            .map_err(RowsFault::Shape)?;
        insert
            .execute(rusqlite::params_from_iter(values))
            .map_err(RowsFault::Engine)?;
    }
    Ok(())
}

/// Why an entry's rows did not land: the entry is not rows of its table,
/// which is a refusal, or the engine's statement failed, which the caller
/// sorts into a refusal or a store's failure as it sorts every landing's.
#[derive(Debug)]
pub(crate) enum RowsFault {
    Shape(String),
    Engine(rusqlite::Error),
}

/// One value bound by its JSON type: null as `NULL`, a boolean as 1 or 0, an
/// integer as an integer, another number as a real, a string as text, and an
/// array or object as its spelling; a `json` column's value always as its
/// spelling, null excepted.
fn bound(
    column_type: ColumnType,
    raw: Option<&RawValue>,
) -> Result<rusqlite::types::Value, String> {
    use rusqlite::types::Value;
    let Some(raw) = raw else {
        return Ok(Value::Null);
    };
    let value: serde_json::Value = serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
    if value.is_null() {
        return Ok(Value::Null);
    }
    if column_type == ColumnType::Json {
        return Ok(Value::Text(raw.get().to_string()));
    }
    Ok(match value {
        serde_json::Value::Bool(b) => Value::Integer(i64::from(b)),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => Value::Integer(i),
            None => Value::Real(n.as_f64().unwrap_or(f64::NAN)),
        },
        serde_json::Value::String(s) => Value::Text(s),
        other => Value::Text(other.to_string()),
    })
}

pub(crate) mod search;

#[cfg(test)]
mod tests;

/// **What a run's authorizer reads by name**: the declared tables and search
/// indexes a named query may read ([`search::readable`]), and the module's
/// own tables, which the run alone admits ([`search::module_tables`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct Readable {
    pub(crate) declared: BTreeSet<String>,
    pub(crate) module: BTreeSet<String>,
}

impl Readable {
    pub(crate) fn of(schema: &SchemaFile) -> Self {
        Readable {
            declared: search::readable(schema),
            module: search::module_tables(schema),
        }
    }
}

/// **The `query` ask's run on the live store**, per `weaver-state-Spec`
/// section 4. The parameters are judged against the declared ones first: the
/// same names, each once, a `text` one a string, an `integer` one an integer
/// from -2^63 to 2^63 - 1, a `boolean` one `true` or `false`, else
/// `parameters`. The statement the proof stood is prepared again from its
/// text under [`run_admits`], with the progress handler registered for this
/// run alone, and both are removed when the run ends, however it ends. Each
/// parameter is bound by its `:name`. The answer adds a row only where the
/// value spelled with `"more":false` stays inside [`QUERY_ANSWER_BOUND`].
///
/// **An error the engine raises while the query runs answers `engine`**, on
/// the planning seat's ruling of 2026-12-17 (found in review): a malformed
/// JSON text, an integer overflow, a value past [`QUERY_LENGTH_BOUND`], a
/// function refused, so a loop's parameter never retires the seam. The
/// progress handler's interruption answers `interrupted`, and `Err` is left
/// for a store that failed ([`store_failed`]).
pub(crate) fn run_query(
    connection: &Connection,
    readable: &Readable,
    query: &ProvenQuery,
    params: &[(String, Strict)],
    deadline: std::time::Instant,
) -> Result<QueryAnswer, rusqlite::Error> {
    match run_query_steps(connection, readable, query, params, deadline) {
        Err(e) if interrupted(&e) => Ok(QueryAnswer::Refused("interrupted")),
        Err(e) if store_failed(&e) => Err(e),
        Err(_) => Ok(QueryAnswer::Refused("engine")),
        answered => answered,
    }
}

/// The run itself: its refusals, its answer, or the engine's error, which
/// [`run_query`] sorts.
fn run_query_steps(
    connection: &Connection,
    readable: &Readable,
    query: &ProvenQuery,
    params: &[(String, Strict)],
    deadline: std::time::Instant,
) -> Result<QueryAnswer, rusqlite::Error> {
    let Some(bindings) = judge_parameters(query, params) else {
        return Ok(QueryAnswer::Refused("parameters"));
    };
    let hooks = QueryHooks::register(connection, readable.clone(), deadline);
    let mut statement = hooks.0.prepare(&query.sql)?;
    let columns: Vec<String> = statement
        .column_names()
        .iter()
        .map(|name| quoted(name))
        .collect();
    let mut out = format!("{{\"columns\":[{}],\"rows\":[", columns.join(","));
    // **A row's `frame` closes its answer**, counted inside the bound with the
    // rows, so the longer end, `more` false, is held for from the first.
    let frame = query
        .frame
        .as_deref()
        .map(|frame| format!(",\"frame\":{}", quoted(frame)))
        .unwrap_or_default();
    let end = |more: bool| format!("],\"more\":{more}{frame}}}");
    let held_for = end(false).len();
    // **The column names count inside the bound**: where the answer with no
    // row would pass it, the statement is stepped not at all.
    if out.len() + held_for > QUERY_ANSWER_BOUND {
        return Ok(QueryAnswer::Refused("bound"));
    }
    for (name, binding) in &bindings {
        let Some(index) = statement.parameter_index(name)? else {
            return Ok(QueryAnswer::Refused("parameters"));
        };
        match binding {
            Binding::Text(text) => statement.raw_bind_parameter(index, text.as_str())?,
            Binding::Integer(number) => statement.raw_bind_parameter(index, number)?,
        }
    }
    let width = statement.column_count();
    let mut rows = statement.raw_query();
    let mut first = true;
    let mut more = false;
    let mut held: u64 = 0;
    loop {
        let row = match rows.next() {
            Ok(Some(row)) => row,
            Ok(None) => break,
            Err(e) => return Err(e),
        };
        // **A query held as a row states the most rows it answers**
        // (`weaver-state-Spec` section 4): one more stands, so `more` is true.
        if query.most_rows.is_some_and(|most| held >= most) {
            more = true;
            break;
        }
        held += 1;
        let mut spelled = String::from("[");
        for index in 0..width {
            if index > 0 {
                spelled.push(',');
            }
            let marked = query.json_columns.get(index).copied().unwrap_or(false);
            match spell_value(row.get_ref(index)?, marked) {
                Some(value) => spelled.push_str(&value),
                None => return Ok(QueryAnswer::Refused("value-type")),
            }
        }
        spelled.push(']');
        let added = usize::from(!first) + spelled.len();
        if out.len() + added + held_for > QUERY_ANSWER_BOUND {
            more = true;
            break;
        }
        if !first {
            out.push(',');
        }
        out.push_str(&spelled);
        first = false;
    }
    drop(rows);
    out.push_str(&end(more));
    Ok(QueryAnswer::Answered(out))
}

/// A parameter's value as it binds: a `boolean` binds as 1 or 0, as a
/// `boolean` column holds it.
enum Binding {
    Text(String),
    Integer(i64),
}

/// **The parameters judged against the declared ones**: exactly the same
/// names, each once, each value of its declared type. `None` refuses
/// `parameters`. Answers each `:name` with its binding.
fn judge_parameters(
    query: &ProvenQuery,
    params: &[(String, Strict)],
) -> Option<Vec<(String, Binding)>> {
    if params.len() != query.parameters.len() {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut bindings = Vec::with_capacity(params.len());
    for (name, value) in params {
        let spelled = format!(":{name}");
        let at = query.parameters.iter().position(|each| *each == spelled)?;
        // A backstop: the member reads the frame strictly, so `params` never
        // names a member twice and no frame reaches this guard failing.
        if !seen.insert(at) {
            return None;
        }
        let binding = match (query.types.get(at)?, value) {
            (ParameterType::Text, Strict::Str(text)) => Binding::Text(text.clone()),
            (ParameterType::Integer, Strict::Int(number)) => {
                Binding::Integer(i64::try_from(*number).ok()?)
            }
            (ParameterType::Integer, Strict::Neg(number)) => Binding::Integer(*number),
            (ParameterType::Boolean, Strict::Bool(flag)) => Binding::Integer(i64::from(*flag)),
            _ => return None,
        };
        bindings.push((spelled, binding));
    }
    Some(bindings)
}

/// **One result value spelled**, per `weaver-state-Spec` section 4: a null as
/// `null`, an integer as a JSON integer, a marked `json` column's text spliced
/// raw where it is a written value whose text is its own compact spelling,
/// and every other text as a JSON string. `None` refuses `value-type`: a real
/// number, a blob, a text that is not valid UTF-8, or a marked value that is
/// not a written value in its own spelling.
fn spell_value(value: rusqlite::types::ValueRef<'_>, marked: bool) -> Option<String> {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Null => Some("null".to_string()),
        ValueRef::Integer(number) => Some(number.to_string()),
        ValueRef::Real(_) | ValueRef::Blob(_) => None,
        ValueRef::Text(bytes) => {
            let text = std::str::from_utf8(bytes).ok()?;
            if !marked {
                return Some(quoted(text));
            }
            let value = parse_strict(bytes).ok()?;
            (written(&value).ok()? == text).then(|| text.to_string())
        }
    }
}

/// Whether the engine's error is the progress handler's interruption.
fn interrupted(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.code == rusqlite::ErrorCode::OperationInterrupted
    )
}

/// **The query's authorizer, progress handler and length limit, for its run
/// alone**: registered on the live connection before the prepare and removed
/// when the run ends, however it ends, so no other ask's statement meets any
/// of them; a landing carries values past any query's bound. The handler is
/// called every 1000 virtual-machine steps and interrupts the statement once
/// `deadline` has passed, and `SQLITE_LIMIT_LENGTH` stands at
/// [`QUERY_LENGTH_BOUND`] (`weaver-state-Spec` section 4). The limit the
/// connection held is kept to restore.
struct QueryHooks<'c>(&'c Connection, Option<i32>);

impl<'c> QueryHooks<'c> {
    fn register(
        connection: &'c Connection,
        readable: Readable,
        deadline: std::time::Instant,
    ) -> Self {
        connection.authorizer(Some(move |context: AuthContext<'_>| {
            if run_admits(&readable.declared, &readable.module, &context.action) {
                Authorization::Allow
            } else {
                Authorization::Deny
            }
        }));
        connection.progress_handler(1000, Some(move || std::time::Instant::now() >= deadline));
        let held = connection
            .set_limit(
                rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH,
                QUERY_LENGTH_BOUND,
            )
            .ok();
        QueryHooks(connection, held)
    }
}

impl Drop for QueryHooks<'_> {
    fn drop(&mut self) {
        self.0
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
        self.0.progress_handler(0, None::<fn() -> bool>);
        if let Some(held) = self.1 {
            let _ = self
                .0
                .set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH, held);
        }
    }
}
