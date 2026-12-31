//! conforms: state-store-is-a-port
//! conforms: state-indexes-built-at-load
//! conforms: state-distillate-lands-whole
//! conforms: state-serve-restricts-to-the-session
//!
//! The embedded engine, per `weaver-state-Spec` section 3: the store the
//! 2026-08-18 ruling elected, opened in memory in the member's process with
//! no file of its own since the operator's rulings of 2026-10-02 on #58, its
//! holdings reaching the disk only as a save point, behind the `sqlite`
//! feature, the one engine that stands.

use rusqlite::Connection;

use crate::store::{
    CustodyFault, Distillate, Election, HeldWrite, ImageFacts, ORIGINS, ProvenAppend, ProvenQuery,
    ProvenRule, ProvenWrite, RecalledEvent, RowIdentity, RowQueries, RowRefused, RunShape,
    SchemaRefusal, Store, origin_rank,
};

mod laid;
use crate::typed::{MeasurementRow, MessageRow, PartRow, SeriesRow, Typed, served, split};
use laid::writes::Change;

/// The embedded engine: one sqlite database in memory, per
/// `weaver-state-Spec` section 3, the store the 2026-08-18 ruling elected and
/// the rulings of 2026-10-02 took off the disk.
pub struct Sqlite {
    connection: Connection,
    /// The laid schema's declared tables by name, stood at open, where a
    /// `Seeding` run's rows land (`weaver-state-Spec` section 3). Empty where
    /// the opener carried no schema.
    declared: std::collections::BTreeMap<String, weaver_types::DeclaredTable>,
    /// The laid schema's named queries as proved at open, held for the
    /// `query` ask.
    proven: Vec<ProvenQuery>,
    /// The laid schema where it declares `queries`, which the rows of that
    /// table are proved against.
    queried: Option<weaver_types::SchemaFile>,
    /// **The queries held as rows**, each with the sha256 of its text, or the
    /// row that does not prove, which leaves none to ask
    /// (`weaver-state-Spec` section 3). Proved again wherever the rows change.
    rows_proven: Result<Vec<(ProvenQuery, String)>, RowRefused>,
    /// The laid schema's named appends as proved at open, which a
    /// `state.append` runs (`weaver-state-Spec` section 4).
    appends: Vec<ProvenAppend>,
    /// The laid schema's prepared writes as proved at open
    /// (`weaver-state-Spec` section 3).
    writes: Vec<ProvenWrite>,
    /// **Each numbered table's highest removed number** (`weaver-state-Spec`
    /// section 4), read from the `state.remove` records at open and raised as
    /// one lands, so no number is given twice.
    removed_through: std::collections::BTreeMap<String, i64>,
    /// **The newest event a save point brought**, by its `id`, 0 where none
    /// did: a turnless write of a declared table up to it is an earlier
    /// install's, which `read` never answers (`weaver-state-Spec` section 4).
    restored_through: i64,
    /// The laid schema's trace filter rules as proved at open, run on every
    /// line in the file's order (`weaver-state-Spec` section 4).
    rules: Vec<ProvenRule>,
    /// **The rules' tables' copied values together**, in bytes of their
    /// spellings (`weaver-state-Spec` section 3): read at open from the rows
    /// the restore stood, raised by each row that lands, and held against
    /// `RULE_TABLES_BOUND`.
    rule_tables: u64,
    /// **Each table taking appends or rules' least trusted origin since the
    /// member opened**, its place in [`ORIGINS`]: read at open from the rows the
    /// restore stood, lowered as a row lands and never raised. A table that
    /// has held no row is absent (`weaver-state-Spec` section 4).
    marks: std::collections::BTreeMap<String, usize>,
    /// What a `query` ask's run reads by name: the declared tables and their
    /// search indexes, and the module's own tables (`weaver-state-Spec`
    /// section 4).
    readable: laid::Readable,
    /// The laid schema's search indexes by name, which an adoption rebuilds
    /// from their tables' rows (`weaver-state-Spec` section 3).
    search: Vec<String>,
}

impl Sqlite {
    /// Stand the store in memory with its schema, per the Spec: the event
    /// and field tables, the typed landing's four, the `turn` table, and the
    /// standing indexes.
    /// The election's own indexes arrive with [`Store::index_election`], read
    /// from the seam's opener, and a save point's holdings with
    /// [`Store::adopt`].
    pub fn stand() -> Result<Sqlite, CustodyFault> {
        let connection = Connection::open_in_memory()
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        // Durability is the save point's, per the Spec: the live store pays
        // no disk write per landing.
        connection
            .execute_batch(
                "PRAGMA journal_mode = MEMORY;
                 PRAGMA synchronous = OFF;
                 CREATE TABLE IF NOT EXISTS event (
                     id       INTEGER PRIMARY KEY,
                     session  TEXT NOT NULL,
                     run      TEXT NOT NULL,
                     turn     TEXT,
                     kind     TEXT NOT NULL,
                     sequence INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS field (
                     event_id INTEGER NOT NULL REFERENCES event(id),
                     key      TEXT NOT NULL,
                     value    TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS event_run_turn ON event (run, turn);
                 CREATE INDEX IF NOT EXISTS event_kind_sequence ON event (kind, sequence);",
            )
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        connection
            .execute_batch(TYPED_SCHEMA)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        connection
            .execute_batch(TURN_TABLE)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        Ok(Sqlite {
            connection,
            declared: std::collections::BTreeMap::new(),
            proven: Vec::new(),
            queried: None,
            rows_proven: Ok(Vec::new()),
            appends: Vec::new(),
            writes: Vec::new(),
            removed_through: std::collections::BTreeMap::new(),
            restored_through: 0,
            rules: Vec::new(),
            rule_tables: 0,
            marks: std::collections::BTreeMap::new(),
            readable: laid::Readable::default(),
            search: Vec::new(),
        })
    }
}

impl Sqlite {
    /// The declared table a distillate's rows land in: a turnless
    /// `state.write` whose `key` pair, spelled as the canonical JSON spells a
    /// string, is a declared table's name or one of its parts, that name, a
    /// `.` and a number from 2 (`weaver-state-Spec` section 3, the operator's
    /// ruling of 2026-12-14). A part's rows join the rows the parts before it
    /// landed. A key admin refuses as no part's number lands in no table.
    /// Answers the table and the part's number, 1 for the table's own name.
    fn rows_table(&self, distillate: &Distillate) -> Option<(&weaver_types::DeclaredTable, u32)> {
        if distillate.kind != "state.write" || distillate.turn.is_some() || self.declared.is_empty()
        {
            return None;
        }
        let (_, key) = distillate.pairs.iter().find(|(key, _)| key == "key")?;
        let key: String = serde_json::from_str(key).ok()?;
        match weaver_types::table_part(&key, |name| self.declared.contains_key(name)) {
            weaver_types::TablePart::Part { table, number } => {
                self.declared.get(table).map(|table| (table, number))
            }
            weaver_types::TablePart::None | weaver_types::TablePart::Malformed { .. } => None,
        }
    }

    /// The named queries the laid schema declared, as proved at open.
    pub fn proven(&self) -> &[ProvenQuery] {
        &self.proven
    }

    /// The named appends the laid schema declared, as proved at open.
    pub fn appends(&self) -> &[ProvenAppend] {
        &self.appends
    }

    /// The prepared writes the laid schema declared, as proved at open.
    pub fn writes(&self) -> &[ProvenWrite] {
        &self.writes
    }

    /// The trace filter rules the laid schema declared, as proved at open.
    pub fn rules(&self) -> &[ProvenRule] {
        &self.rules
    }

    /// The append or the prepared write of the laid schema under `name`: no
    /// name stands for both, which the parse holds.
    fn named_change(&self, name: &str) -> Option<Change<'_>> {
        let append = self.appends.iter().find(|append| append.name == name);
        append.map(Change::Append).or_else(|| {
            let write = self.writes.iter().find(|write| write.name == name);
            write.map(Change::Write)
        })
    }

    /// **The change a record names**, by its `append` or its `write` pair read
    /// as a JSON string, where that does what the record's kind says.
    fn recorded_change(&self, distillate: &Distillate) -> Option<Change<'_>> {
        let (does, member) = change_kind(&distillate.kind)?;
        let name: String = serde_json::from_str(pair(distillate, member)?).ok()?;
        self.named_change(&name)
            .filter(|change| change.does() == does)
    }

    /// Each table whose rows' numbers the store assigns and a write may
    /// remove, with its key's column.
    fn numbered(&self) -> std::collections::BTreeMap<String, String> {
        self.writes
            .iter()
            .filter(|write| write.does == weaver_types::WriteAction::Remove)
            .filter_map(|write| Some((write.table.clone(), write.numbered.clone()?)))
            .collect()
    }

    /// **The tables a `state.clear` must name**, in the nine's order: those of
    /// the nine the laid schema declares (`weaver-state-Spec` section 4).
    fn clearable(&self) -> Vec<String> {
        weaver_types::FIXED_TABLES
            .iter()
            .filter(|fixed| self.declared.contains_key(fixed.name))
            .map(|fixed| fixed.name.to_string())
            .collect()
    }

    /// **Prove the rows of `queries` as the store holds them now**, on a
    /// scratch store of their own. A refusal is held and changes nothing else:
    /// the harness refuses the load that would serve over it, and no save
    /// point is taken.
    fn prove_rows(&mut self) {
        let Some(schema) = &self.queried else {
            return;
        };
        self.rows_proven = match Sqlite::stand() {
            Ok(scratch) => laid::prove_rows(&self.connection, &scratch.connection, schema),
            Err(e) => Err(RowRefused {
                name: weaver_types::QUERIES_TABLE.into(),
                fault: format!("the proof's scratch store does not stand: {e:?}"),
            }),
        };
        if let Err(row) = &self.rows_proven {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!(
                    "a row of queries does not prove: {}: {}", row.name, row.fault
                )})
            );
        }
    }

    /// **A query by its name, the schema's or a row's**: no name stands in
    /// both places, which the rows' proof holds.
    fn named_query(&self, name: &str) -> Option<&ProvenQuery> {
        let rows = self.rows_proven.iter().flatten().map(|(query, _)| query);
        self.proven
            .iter()
            .chain(rows)
            .find(|each| each.name == name)
    }

    /// Read the least trusted origin of every table a running agent's rows land
    /// in, from its rows.
    fn read_marks(&self) -> Result<std::collections::BTreeMap<String, usize>, rusqlite::Error> {
        let appended = self.appends.iter().map(|a| a.table.clone());
        let ruled = self.rules.iter().map(|r| r.table.clone());
        let written = self.writes.iter().map(|w| w.table.clone());
        let tables = appended.chain(ruled).chain(written).collect();
        laid::read_marks(&self.connection, &tables)
    }
}

/// A pair's value read as JSON, or `None` where the pair is absent.
fn pair<'a>(distillate: &'a Distillate, key: &str) -> Option<&'a str> {
    distillate
        .pairs
        .iter()
        .find(|(each, _)| each == key)
        .map(|(_, value)| value.as_str())
}

/// **What a record of a row's change does, and the member that names it**, by
/// the record's kind.
fn change_kind(kind: &str) -> Option<(weaver_types::WriteAction, &'static str)> {
    use weaver_types::WriteAction;
    match kind {
        "state.append" => Some((WriteAction::Add, "append")),
        "state.change" => Some((WriteAction::Change, "write")),
        "state.remove" => Some((WriteAction::Remove, "write")),
        _ => None,
    }
}

impl Store for Sqlite {
    /// **Stand the laid schema**, per `weaver-state-Spec` section 3: prove
    /// every named query, append and rule on a scratch connection first, then
    /// stand each declared table on the live one in one transaction, so a
    /// schema that does not stand whole stands nothing. A scratch store that
    /// does not stand, or a transaction that does not open or commit, is the
    /// store's fault and never the schema's.
    fn stand_schema(&mut self, schema: &weaver_types::SchemaFile) -> Result<(), SchemaRefusal> {
        let scratch = Sqlite::stand().map_err(|e| SchemaRefusal::Store {
            fault: format!("the proof's scratch store does not stand: {e:?}"),
        })?;
        laid::nine_tables(schema)?;
        let proven = laid::prove_queries(&scratch.connection, schema)?;
        let appends = laid::prove_appends(&scratch.connection, schema)?;
        let writes = laid::prove_writes(&scratch.connection, schema)?;
        let rules = laid::rules::prove_rules(&scratch.connection, schema)?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|e| SchemaRefusal::Store {
                fault: format!("the tables' transaction does not open: {e}"),
            })?;
        laid::stand_tables(&transaction, schema)?;
        transaction.commit().map_err(|e| SchemaRefusal::Store {
            fault: format!("the tables' transaction does not commit: {e}"),
        })?;
        self.declared = schema
            .table
            .iter()
            .map(|t| (t.name.clone(), t.clone()))
            .collect();
        self.proven = proven;
        self.appends = appends;
        self.writes = writes;
        self.rules = rules;
        self.readable = laid::Readable::of(schema);
        self.search = laid::search::names(schema);
        self.queried = self
            .declared
            .contains_key(weaver_types::QUERIES_TABLE)
            .then(|| schema.clone());
        self.prove_rows();
        Ok(())
    }

    /// Build the election's indexes, at load and never mid-serve, per the
    /// Spec: one partial index per elected key path, so extension within a
    /// session is rows accumulating under standing indexes.
    fn index_election(&mut self, election: &Election) -> Result<(), CustodyFault> {
        build_indexes(&self.connection, election)
    }

    /// Land one distillate, whole or not at all, per the Spec: the event
    /// row and its field rows in one transaction that rolls back entire on
    /// any failure, because a distillate held in part would be an
    /// attributable envelope over missing pairs. **The laid rules run last in
    /// the same transaction**, each row in a save point of its own, so a rule's
    /// row lands with its event and a refused one costs itself alone.
    fn land(
        &mut self,
        distillate: &Distillate,
    ) -> Result<Vec<crate::filter::RuleLanding>, CustodyFault> {
        let rows_table = self
            .rows_table(distillate)
            .map(|(table, number)| (table.clone(), number));
        // **A `state.clear` names exactly the nine the schema declares**, in
        // their order, or it is refused and dropped whole, as a malformed
        // distillate is (`weaver-state-Spec` section 4).
        let clear = if distillate.kind == "state.clear" {
            let named: Option<Vec<String>> =
                pair(distillate, "tables").and_then(|tables| serde_json::from_str(tables).ok());
            // A schema declaring none of the nine has nothing to clear, so
            // its empty list is refused as any other is (section 4).
            let clearable = self.clearable();
            if clearable.is_empty() || named.as_ref() != Some(&clearable) {
                return Err(CustodyFault::LandingRefused(
                    "a state.clear naming other tables than the nine the schema declares".into(),
                ));
            }
            named
        } else {
            None
        };
        // **A record of a row's change runs its append or its write** in the
        // same transaction as its event row (`weaver-state-Spec` section 4):
        // one the laid schema declares, that does what the record's kind says
        // and names its own table, or nothing of it lands.
        let changed = if change_kind(&distillate.kind).is_some() {
            let Some(change) = self.recorded_change(distillate) else {
                return Err(CustodyFault::LandingRefused(format!(
                    "a {} naming no such change of the laid schema",
                    distillate.kind
                )));
            };
            let table: Option<String> =
                pair(distillate, "table").and_then(|table| serde_json::from_str(table).ok());
            let declared = self.declared.get(change.table());
            let Some(declared) = declared.filter(|d| table.as_ref() == Some(&d.name)) else {
                return Err(CustodyFault::LandingRefused(format!(
                    "a {} naming another table than {}",
                    distillate.kind,
                    change.table()
                )));
            };
            Some((change.owned(), declared.clone()))
        } else {
            None
        };
        let mut transaction = self.connection.transaction().map_err(landing_fault)?;
        // The two inserts ride cached statements: one prepare per schema
        // for the store's life rather than one per event, with the
        // transaction boundary unchanged.
        {
            let mut insert_event = transaction
                .prepare_cached(
                    "INSERT INTO event (session, run, turn, kind, sequence)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(landing_fault)?;
            insert_event
                .execute(rusqlite::params![
                    distillate.session,
                    distillate.run,
                    distillate.turn,
                    distillate.kind,
                    distillate.sequence
                ])
                .map_err(landing_fault)?;
        }
        let event_id = transaction.last_insert_rowid();
        // The named members land typed and the rest verbatim, per
        // `weaver-state-Spec` section 3, both inside the one transaction.
        let (typed, verbatim) = split(&distillate.kind, &distillate.pairs);
        {
            let mut insert_field = transaction
                .prepare_cached("INSERT INTO field (event_id, key, value) VALUES (?1, ?2, ?3)")
                .map_err(landing_fault)?;
            for (key, value) in &verbatim {
                insert_field
                    .execute(rusqlite::params![event_id, key, value])
                    .map_err(landing_fault)?;
            }
        }
        land_typed(&transaction, event_id, &typed).map_err(landing_fault)?;
        if let Some(turn) = turn_row(distillate)? {
            land_turn(&transaction, distillate, event_id, &turn).map_err(landing_fault)?;
        }
        // **A `Seeding` run's rows land in their declared table in the same
        // transaction**, per `weaver-state-Spec` section 3: a turnless
        // `state.write` whose key names a declared table. A loop's write
        // carries its turn and never lands in one.
        let mut laid_marks = None;
        let mut rule_tables = self.rule_tables;
        if let Some((table, number)) = rows_table.as_ref() {
            let value = distillate
                .pairs
                .iter()
                .find(|(key, _)| key == "value")
                .map(|(_, value)| value.as_str())
                .unwrap_or("null");
            laid::land_rows(&transaction, table, *number == 1, value).map_err(
                |fault| match fault {
                    laid::RowsFault::Shape(why) => CustodyFault::LandingRefused(why),
                    laid::RowsFault::Engine(e) => landing_fault(e),
                },
            )?;
            // **An install's rows lower the mark of a table taking appends or
            // rules** as an append's row does (`weaver-state-Spec` section 4),
            // read inside the transaction, so a read that fails lands nothing.
            // Admin installs no row of a rule's table; one that reached here
            // counts in the rules' tables' sum as any row does.
            let ruled = self.rules.iter().any(|rule| rule.table == table.name);
            if ruled {
                rule_tables = laid::rules::tables_size(&transaction, &self.declared, &self.rules)
                    .map_err(landing_fault)?;
            }
            let written = self.writes.iter().any(|write| write.table == table.name);
            if ruled || written || self.appends.iter().any(|append| append.table == table.name) {
                let tables = std::collections::BTreeSet::from([table.name.clone()]);
                laid_marks = Some(laid::read_marks(&transaction, &tables).map_err(landing_fault)?);
            }
        }
        for table in clear.iter().flatten() {
            transaction
                .execute(&format!("DELETE FROM \"{table}\""), [])
                .map_err(landing_fault)?;
        }
        let mut landed_origin = None;
        if let Some((change, table)) = &changed {
            landed_origin = laid::writes::land_write(
                &transaction,
                table,
                change.borrowed(),
                pair(distillate, "values").unwrap_or("null"),
                pair(distillate, "before"),
                self.removed_through.get(&table.name).copied(),
            )
            .map_err(|fault| match fault {
                laid::RowsFault::Shape(why) => CustodyFault::LandingRefused(why),
                laid::RowsFault::Engine(e) => landing_fault(e),
            })?;
        }
        let landings =
            laid::rules::run_rules(&mut transaction, &self.rules, distillate, &mut rule_tables)
                .map_err(landing_fault)?;
        transaction.commit().map_err(landing_fault)?;
        self.rule_tables = rule_tables;
        // **The mark is lowered as a row lands**, never raised.
        let mut lowered: Vec<(String, usize)> = laid_marks.into_iter().flatten().collect();
        for landing in landings.iter().filter(|landing| landing.result.is_ok()) {
            if let Some(rule) = self.rules.iter().find(|rule| rule.name == landing.rule) {
                lowered.push((rule.table.clone(), origin_rank(laid::rules::FILTER_ORIGIN)));
            }
        }
        if let Some((change, table)) = &changed {
            let does = change.borrowed().does();
            if does == weaver_types::WriteAction::Remove {
                // **A removed row's number is not given again.**
                let removed = self.numbered().get(&table.name).and_then(|key| {
                    laid::writes::number_of(key, pair(distillate, "before").unwrap_or("null"))
                });
                if let Some(number) = removed {
                    laid::writes::raise(&mut self.removed_through, table.name.clone(), number);
                }
            } else {
                let rank = origin_rank(landed_origin.as_deref().unwrap_or(""));
                lowered.push((table.name.clone(), rank));
            }
        }
        for (table, rank) in lowered {
            self.marks
                .entry(table)
                .and_modify(|held| *held = (*held).min(rank))
                .or_insert(rank);
        }
        // **Rows of `queries` that landed or left are proved again.**
        let queries = weaver_types::QUERIES_TABLE;
        if rows_table.is_some_and(|(table, _)| table.name == queries)
            || clear.iter().flatten().any(|table| table == queries)
        {
            self.prove_rows();
        }
        Ok(landings)
    }

    fn append_named(&self, distillate: &Distillate) -> Option<bool> {
        change_kind(&distillate.kind).map(|_| self.recorded_change(distillate).is_some())
    }

    fn prepare(
        &self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Result<crate::store::PrepareAnswer, CustodyFault> {
        let change = self.named_change(name);
        let Some((change, table)) = change.and_then(|c| Some((c, self.declared.get(c.table())?)))
        else {
            return Ok(crate::store::PrepareAnswer::Refused("unknown-write"));
        };
        laid::writes::prepare(&self.connection, table, change, values)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))
    }

    fn tables(&self) -> Result<Option<String>, CustodyFault> {
        laid::tables_spelling(&self.connection, &self.declared)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))
    }

    fn row_queries(&self) -> RowQueries {
        match (&self.queried, &self.rows_proven) {
            (None, _) => RowQueries::Undeclared,
            (_, Ok(rows)) => RowQueries::Proved(
                rows.iter()
                    .map(|(query, sha256)| RowIdentity {
                        name: query.name.clone(),
                        sha256: sha256.clone(),
                        frame_sha256: query.frame.as_deref().map(laid::sha256_hex),
                    })
                    .collect(),
            ),
            (_, Err(row)) => RowQueries::Refused(row.clone()),
        }
    }

    fn mark(&self, query: &str) -> Option<&'static str> {
        let query = self.named_query(query)?;
        // **A query that reads `part` is marked `external`** whatever else it
        // reads, since a `part` row holds a message's text, the world's
        // included, and the store keeps no origin on it (section 4).
        if query.reads_part {
            return Some(ORIGINS[0]);
        }
        query
            .reads_appended
            .iter()
            .filter_map(|table| self.marks.get(table))
            .min()
            .map(|rank| ORIGINS[*rank])
    }

    fn query(
        &self,
        name: &str,
        params: &[(String, weaver_types::write_grammar::Strict)],
        deadline: std::time::Instant,
    ) -> Result<crate::store::QueryAnswer, CustodyFault> {
        let Some(query) = self.named_query(name) else {
            return Ok(crate::store::QueryAnswer::Refused("unknown-query"));
        };
        laid::run_query(&self.connection, &self.readable, query, params, deadline)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))
    }

    fn is_table_part(&self, distillate: &Distillate) -> bool {
        self.rows_table(distillate).is_some()
    }

    /// **Retire the declared session's holdings and record the opener in one
    /// transaction**, which is the one act the preload path adds over the
    /// first door's, per `weaver-state-Spec` section 4. The delete runs
    /// before any distillate lands, so re-running a preload replaces the
    /// session's holdings rather than appending to them, and a dead driver's
    /// prefix needs no cleanup act because the next opener is the cleanup.
    ///
    /// **The first door's path performs no retirement and gains no branch.**
    /// This is a second entry point rather than a flag on the first, so a
    /// tee's opener cannot delete holdings by taking a wrong turn.
    fn retire_and_index(&mut self, session: &str, election: &Election) -> Result<(), CustodyFault> {
        let fault = |e: rusqlite::Error| CustodyFault::LandingFailed(e.to_string());
        let transaction = self.connection.transaction().map_err(fault)?;
        // The field and typed rows go by their events' ids rather than by a
        // join, so the delete is bounded to this session and cannot reach a
        // row whose event belongs to another.
        for table in ["field", "part", "message", "series", "measurement", "turn"] {
            transaction
                .execute(
                    &format!(
                        "DELETE FROM {table} \
                         WHERE event_id IN (SELECT id FROM event WHERE session = ?1)"
                    ),
                    rusqlite::params![session],
                )
                .map_err(fault)?;
        }
        transaction
            .execute(
                "DELETE FROM event WHERE session = ?1",
                rusqlite::params![session],
            )
            .map_err(fault)?;
        // **The index build joins the delete's transaction**, per the
        // contract's same-transaction claim as the audit of 2026-08-26 read
        // it: the retirement and the opener's recording commit together or
        // not at all, so a death between them cannot leave a retired
        // session with the old election's indexes standing over it. The
        // standing election's indexes go first, as an adoption's do, so the
        // indexes that stand are this election's alone and a save point taken
        // under it loads under it.
        drop_elected_indexes(&transaction)?;
        build_indexes(&transaction, election)?;
        transaction.commit().map_err(fault)?;
        Ok(())
    }

    /// The replay query, per `weaver-coordinator-state-contract` section 2: every
    /// held event of the declared session, whole, in landing order. No kind
    /// filter and no bound, which is what separates it from `recall` - a
    /// replay reads the rendered contributions and the recorded measurements
    /// as well as the four message kinds, and a walk that skipped any of them
    /// would replay a conversation the record does not hold.
    fn replay(&self, session: &str) -> Result<Vec<RecalledEvent>, CustodyFault> {
        let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
        let mut events_query = self
            .connection
            .prepare_cached(
                "SELECT id, session, run, turn, kind, sequence FROM event
                 WHERE session = ?1
                 ORDER BY id",
            )
            .map_err(fault)?;
        let rows: Vec<(i64, String, String, Option<String>, String, i64)> = events_query
            .query_map([session], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .map_err(fault)?
            .collect::<Result<_, _>>()
            .map_err(fault)?;
        let mut replayed = Vec::with_capacity(rows.len());
        for (id, session, run, turn, kind, sequence) in rows {
            let pairs = pairs_of(&self.connection, id)?;
            replayed.push(RecalledEvent {
                session,
                run,
                turn,
                kind,
                sequence,
                pairs,
            });
        }
        Ok(replayed)
    }

    /// How many events stand, a custody fact the tests read.
    fn held(&self) -> Result<i64, CustodyFault> {
        self.connection
            .query_row("SELECT COUNT(*) FROM event", [], |row| row.get(0))
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))
    }

    /// The shape ask's query, per `weaver-state-Spec` section 4: the runs
    /// in first-landed order, the `id` column being custody's own order
    /// key, each carrying its kinds and their counts as the envelope
    /// spelled them. An organized envelope fact carrying no judgment about
    /// what any count means to a turn, per the three-way division.
    fn shape(&self, session: &str) -> Result<Vec<RunShape>, CustodyFault> {
        let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
        let mut runs_query = self
            .connection
            .prepare_cached(
                "SELECT run FROM event WHERE session = ?1
                 GROUP BY run ORDER BY MIN(id)",
            )
            .map_err(fault)?;
        let runs: Vec<String> = runs_query
            .query_map([session], |row| row.get(0))
            .map_err(fault)?
            .collect::<Result<_, _>>()
            .map_err(fault)?;
        let mut kinds_query = self
            .connection
            .prepare_cached(
                "SELECT kind, COUNT(*) FROM event WHERE session = ?1 AND run = ?2
                 GROUP BY kind ORDER BY kind",
            )
            .map_err(fault)?;
        let mut shaped = Vec::with_capacity(runs.len());
        for run in runs {
            let kinds: Vec<(String, i64)> = kinds_query
                .query_map([session, run.as_str()], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .map_err(fault)?
                .collect::<Result<_, _>>()
                .map_err(fault)?;
            shaped.push(RunShape { run, kinds });
        }
        Ok(shaped)
    }

    /// The recall query, per `weaver-state-Spec` section 4: the event rows
    /// of the four message kinds and of `message.restored` with their field
    /// pairs, ordered by the
    /// `id` column, bounded where asked to the distinct session, run, and
    /// turn triples of the most recent turns by id, the rows outside them
    /// left unread. A turn counts only where it holds a row of the kinds
    /// answered, so an open turn with no message yet takes no place of the
    /// bound. The bound keys the whole turn identity because a turn
    /// label recurs across runs, and a label alone would recall an older
    /// run's turn beside its namesake.
    fn recall(
        &self,
        session: &str,
        last_turns: Option<u64>,
    ) -> Result<Vec<RecalledEvent>, CustodyFault> {
        let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
        let bound: Option<Vec<(String, String, String)>> = match last_turns {
            None => None,
            Some(count) => {
                let mut turns_query = self
                    .connection
                    .prepare_cached(
                        "SELECT session, run, turn FROM (
                             SELECT session, run, turn, MAX(id) AS last FROM event
                             WHERE turn IS NOT NULL AND session = ?1
                             GROUP BY session, run, turn
                             HAVING SUM(kind IN ('message.system', 'message.user',
                                                 'message.assistant', 'message.tool_result',
                                                 'message.restored')) > 0
                         ) ORDER BY last DESC LIMIT ?2",
                    )
                    .map_err(fault)?;
                let turns: Vec<(String, String, String)> = turns_query
                    // A bound past the engine's integer bounds nothing less
                    // than everything, so it saturates rather than wrapping
                    // into a negative limit the engine reads as none.
                    .query_map(
                        rusqlite::params![session, i64::try_from(count).unwrap_or(i64::MAX)],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .map_err(fault)?
                    .collect::<Result<_, _>>()
                    .map_err(fault)?;
                Some(turns)
            }
        };
        let mut events_query = self
            .connection
            .prepare_cached(
                "SELECT id, session, run, turn, kind, sequence FROM event
                 WHERE session = ?1
                   AND kind IN ('message.system', 'message.user',
                                'message.assistant', 'message.tool_result',
                                'message.restored')
                 ORDER BY id",
            )
            .map_err(fault)?;
        let rows: Vec<(i64, String, String, Option<String>, String, i64)> = events_query
            .query_map([session], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .map_err(fault)?
            .collect::<Result<_, _>>()
            .map_err(fault)?;
        let mut recalled = Vec::new();
        for (id, session, run, turn, kind, sequence) in rows {
            if let (Some(kept), Some(turn_ref)) = (&bound, &turn)
                && !kept
                    .iter()
                    .any(|(s, r, t)| s == &session && r == &run && t == turn_ref)
            {
                continue;
            }
            if bound.is_some() && turn.is_none() {
                continue;
            }
            let pairs = pairs_of(&self.connection, id)?;
            recalled.push(RecalledEvent {
                session,
                run,
                turn,
                kind,
                sequence,
                pairs,
            });
        }
        Ok(recalled)
    }

    /// The turnless `message.system` rows of the session's newest run that
    /// holds any, in landing order with their pairs, per `weaver-state-Spec`
    /// section 4's identity ask: every load records the prefix it seated,
    /// so the one in force is the newest run's.
    fn identity(&self, session: &str) -> Result<Vec<RecalledEvent>, CustodyFault> {
        identity_of(&self.connection, session)
    }

    /// The `state.write` row of greatest `id` in the session whose `key` pair
    /// holds the key's canonical JSON, the spelling the tee carried for it,
    /// and which carries a `value` pair, per `weaver-state-Spec` section 4's
    /// read ask. The value is read through `pairs_of`, the one reader every
    /// answer uses. A row without its `value` pair, which a preload door's
    /// election can land, is not a write this store holds. The row's `run`,
    /// `sequence` and `id` come back beside the value, `written` naming the
    /// write chosen. **A declared table's rows are read by a named query and
    /// not here**: a turnless write whose key is a declared table's name, or a
    /// part's, is an install's, and one a save point brought
    /// ([`Sqlite::restored_through`]) is passed over. The run that lands it
    /// reads it back, which is how an install proves each write.
    fn read(&self, session: &str, key: &str) -> Result<Option<HeldWrite>, CustodyFault> {
        use rusqlite::OptionalExtension;
        let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
        let spelled = serde_json::to_string(key)
            .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        let installed = match weaver_types::table_part(key, |n| self.declared.contains_key(n)) {
            weaver_types::TablePart::Part { .. } => self.restored_through,
            weaver_types::TablePart::None | weaver_types::TablePart::Malformed { .. } => 0,
        };
        let newest: Option<(i64, String, i64)> = self
            .connection
            .prepare_cached(
                "SELECT event.id, event.run, event.sequence FROM event
                 JOIN field AS keyed ON keyed.event_id = event.id
                  AND keyed.key = 'key' AND keyed.value = ?2
                 JOIN field AS valued ON valued.event_id = event.id
                  AND valued.key = 'value'
                 WHERE event.session = ?1 AND event.kind = 'state.write'
                  AND NOT (event.turn IS NULL AND event.id <= ?3)
                 ORDER BY event.id DESC LIMIT 1",
            )
            .map_err(fault)?
            .query_row(rusqlite::params![session, spelled, installed], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()
            .map_err(fault)?;
        let Some((id, run, sequence)) = newest else {
            return Ok(None);
        };
        let unsigned = |n: i64| {
            u64::try_from(n)
                .map_err(|_| CustodyFault::StoreUnavailable(format!("a negative event number {n}")))
        };
        let (sequence, landed) = (unsigned(sequence)?, unsigned(id)?);
        Ok(pairs_of(&self.connection, id)?
            .into_iter()
            .find(|(member, _)| member == "value")
            .map(|(_, value)| HeldWrite {
                value,
                run,
                sequence,
                landed,
            }))
    }
    /// The whole database through the engine's serialization interface,
    /// per `weaver-state-Spec` sections 1 and 3.
    fn image(&self) -> Result<Vec<u8>, CustodyFault> {
        let data = self
            .connection
            .serialize(rusqlite::MAIN_DB)
            .map_err(|e| CustodyFault::SavePoint(format!("serialize: {e}")))?;
        Ok(data.to_vec())
    }

    /// What the image says of itself, read from a scratch copy: the engine
    /// adopts an image lazily and bytes that are no database fault on their
    /// first use, so the scratch copy must pass the engine's own check and
    /// hold the event table, and then its catalog and its last landing are
    /// read exactly as the live store's are, so the facts a stamp claims
    /// can be held against the bytes before anything is adopted. **What the
    /// scratch copy would not show is judged first**: an image in another
    /// encoding reads there and in no live store ([`super::names_utf8`]).
    /// **The check is the engine's `integrity_check`**, which looks each row up
    /// in every index of its table, where `quick_check` counts entries alone.
    fn judge_image(&self, image: &[u8], session: &str) -> Result<ImageFacts, CustodyFault> {
        // Test-only hook kept here (#118): counts judgments for the restore test.
        #[cfg(test)]
        JUDGED.with(|count| count.set(count.get() + 1));
        let fault =
            |what: &str, e: rusqlite::Error| CustodyFault::SavePoint(format!("{what}: {e}"));
        let mut probe = Connection::open_in_memory().map_err(|e| fault("probe", e))?;
        probe
            .deserialize_read_exact(rusqlite::MAIN_DB, image, image.len(), true)
            .map_err(|e| fault("deserialize", e))?;
        if !super::names_utf8(image) {
            return Err(CustodyFault::SavePoint(
                "the image's header does not name UTF-8".into(),
            ));
        }
        let verdict: String = probe
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|e| fault("integrity_check", e))?;
        if verdict != "ok" {
            return Err(CustodyFault::SavePoint(format!(
                "integrity_check: {verdict}"
            )));
        }
        probe
            .prepare("SELECT id FROM event LIMIT 0")
            .map_err(|e| fault("event table", e))?;
        Ok(ImageFacts {
            schema: schema_of(&probe)?,
            position: position_of(&probe)?,
            identity: identity_of(&probe, session)?,
        })
    }

    /// Replace the holdings whole with the image's, **as a commit step**, per
    /// the operator's rulings of 2026-10-05 and 2026-10-06 on #1: the image is
    /// judged on a scratch copy, every index in the election's generated form
    /// is dropped from that copy and the active election's are built in their
    /// place, so the index set after adoption is exactly this load's, each
    /// search index of the laid schema is judged to carry no setting and
    /// rebuilt from its table's rows on that copy, and the finished copy is
    /// serialized and swapped into the live connection whole, so a failure
    /// anywhere before the swap leaves the live holdings standing and the swap
    /// itself takes an image already proven to deserialize. The statement cache
    /// is dropped after the swap because every cached statement was prepared
    /// against the holdings that left. **The image is the one `judge_image`
    /// passed**: the member judges a save point before it commits one, so the
    /// commit does not run the engine's whole-image check a second time over up
    /// to a gibibyte (the operator's ruling of 2026-10-08 on #99, N1); an image
    /// that is no database still refuses here, at the index rebuild.
    fn adopt(&mut self, image: &[u8], election: &Election) -> Result<(), CustodyFault> {
        let fault =
            |what: &str, e: rusqlite::Error| CustodyFault::SavePoint(format!("{what}: {e}"));
        let mut scratch = Connection::open_in_memory().map_err(|e| fault("scratch", e))?;
        scratch
            .deserialize_read_exact(rusqlite::MAIN_DB, image, image.len(), false)
            .map_err(|e| fault("deserialize", e))?;
        lift_size_limit(&scratch)?;
        // **An image taken before the store's `turn` table stands it empty**
        // (`weaver-state-Spec` section 4), on the scratch copy as every other
        // derivation is; an image that holds it is left as it is. Its rows are
        // never derived from the older events.
        scratch
            .execute_batch(TURN_TABLE)
            .map_err(|e| fault("the turn table", e))?;
        drop_elected_indexes(&scratch)?;
        build_indexes(&scratch, election)?;
        // **A search index is rebuilt and never carried** (`weaver-state-Spec`
        // section 3): the engine's check does not hold one to its table's
        // rows, so the index a load stands is built from the rows it stands.
        // The rebuild leaves the module's settings, so an image that carries
        // one is refused first, and nothing of it reaches the live holdings.
        if let Some(name) =
            laid::search::setting(&scratch, &self.search).map_err(|e| fault("a search index", e))?
        {
            return Err(CustodyFault::SavePoint(format!(
                "a search index: {name}_config holds a setting this member never writes"
            )));
        }
        laid::search::rebuild(&scratch, &self.search).map_err(|e| fault("a search index", e))?;
        let finished = scratch
            .serialize(rusqlite::MAIN_DB)
            .map_err(|e| fault("serialize finished", e))?
            .to_vec();
        drop(scratch);
        self.connection
            .deserialize_read_exact(rusqlite::MAIN_DB, &finished[..], finished.len(), false)
            .map_err(|e| fault("swap", e))?;
        lift_size_limit(&self.connection)?;
        self.connection.flush_prepared_statement_cache();
        self.restored_through = self
            .connection
            .query_row("SELECT coalesce(max(id), 0) FROM event", [], |row| {
                row.get(0)
            })
            .map_err(|e| fault("the newest event", e))?;
        // **The mark is read again from the rows the restore stood.**
        self.marks = self
            .read_marks()
            .map_err(|e| fault("the appended and rules' tables' origins", e))?;
        // **So are the numbers removed rows held** (section 4).
        self.removed_through = laid::writes::read_removed(&self.connection, &self.numbered())
            .map_err(|e| fault("the removed rows' numbers", e))?;
        // **So is the rules' tables' sum** (`weaver-state-Spec` section 3).
        self.rule_tables = laid::rules::tables_size(&self.connection, &self.declared, &self.rules)
            .map_err(|e| fault("the rules' tables' sum", e))?;
        // **The restored rows of `queries` are proved here, each load.** One
        // that does not prove refuses no adoption: a run that replaces the
        // rows must be able to stand over them (`weaver-state-Spec` section 3).
        self.prove_rows();
        Ok(())
    }

    /// The schema as text, per [`schema_of`].
    fn schema(&self) -> Result<String, CustodyFault> {
        schema_of(&self.connection)
    }

    /// The schema as text with the store's `turn` table left out, the
    /// catalog this crate stood before it.
    fn schema_before_turn(&self) -> Result<String, CustodyFault> {
        Ok(without_turn(&schema_of(&self.connection)?))
    }

    /// The position the holdings cover, per [`position_of`].
    fn position(&self) -> Result<Option<crate::save_point::Stamp>, CustodyFault> {
        position_of(&self.connection)
    }
}

/// The schema as text: every object the catalog holds with its statement, in
/// a fixed order, **the declared tables and the election's generated indexes
/// among them**, per `weaver-state-Spec` section 3 on the operator's ruling of
/// 2026-10-05 on #1 and the operator's ruling of 2026-12-11 that the tee's
/// filter is part of the schema, so a save point taken under another election
/// is a save point that disagrees. Read on the live connection and on a
/// scratch copy of an image alike, so the two compare.
fn schema_of(connection: &Connection) -> Result<String, CustodyFault> {
    let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
    let mut query = connection
        .prepare_cached(
            "SELECT type, name, sql FROM sqlite_master
             WHERE sql IS NOT NULL
             ORDER BY type, name",
        )
        .map_err(fault)?;
    let rows: Vec<(String, String, String)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(fault)?
        .collect::<Result<_, _>>()
        .map_err(fault)?;
    let mut text = String::new();
    for (kind, name, sql) in rows {
        text.push_str(&kind);
        text.push(' ');
        text.push_str(&name);
        text.push('\n');
        text.push_str(&sql);
        text.push('\n');
    }
    Ok(text)
}

/// **The catalog text with the store's `turn` table left out**: its entry in
/// [`schema_of`]'s spelling, `table turn` and its statement, removed whole.
/// A catalog without it is returned as it stands.
fn without_turn(schema: &str) -> String {
    let mut text = String::with_capacity(schema.len());
    let mut lines = schema.split_inclusive('\n');
    while let Some(line) = lines.next() {
        if line == "table turn\n" {
            // The statement follows its name: skip the lines up to the next
            // entry's name. A statement's own lines never start with a type.
            for next in lines.by_ref() {
                if ENTRY_TYPES
                    .iter()
                    .any(|kind| next.starts_with(&format!("{kind} ")))
                {
                    text.push_str(next);
                    break;
                }
            }
            continue;
        }
        text.push_str(line);
    }
    text
}

/// The `type` values [`schema_of`] spells an entry's name line with.
const ENTRY_TYPES: [&str; 4] = ["index", "table", "trigger", "view"];

/// The position the holdings cover: the last landed event by the `id`
/// column, custody's own order key, and the last turn its run carries by the
/// same order, read as the number of a `t-<n>` key and zero where the run
/// holds no turn. **The turn is looked up under the last event's session as
/// well as its run**, because the store holds every session and a run
/// reference is distinct only within one. Read on the live connection and on
/// a scratch copy of an image alike.
fn position_of(connection: &Connection) -> Result<Option<crate::save_point::Stamp>, CustodyFault> {
    use rusqlite::OptionalExtension;
    let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
    let last: Option<(String, String, i64)> = connection
        .prepare_cached("SELECT session, run, sequence FROM event ORDER BY id DESC LIMIT 1")
        .map_err(fault)?
        .query_row([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()
        .map_err(fault)?;
    let Some((session, run, sequence)) = last else {
        return Ok(None);
    };
    let turn: Option<String> = connection
        .prepare_cached(
            "SELECT turn FROM event WHERE session = ?1 AND run = ?2 AND turn IS NOT NULL
             ORDER BY id DESC LIMIT 1",
        )
        .map_err(fault)?
        .query_row([&session, &run], |row| row.get(0))
        .optional()
        .map_err(fault)?;
    // **A value the stamp cannot represent refuses the position and never
    // defaults**: a sequence below zero, or a turn key that is not `t-<n>`,
    // is holdings this member never landed from the canonical form, and a
    // stamp reading zero over them would pass the judgment with a false
    // lineage. Zero is the reading only where the run holds no turn.
    let turn = match turn.as_deref() {
        None => 0,
        Some(key) => key
            .strip_prefix("t-")
            .and_then(|n| n.parse::<u64>().ok())
            .ok_or_else(|| CustodyFault::SavePoint(format!("turn key {key:?} is not t-<n>")))?,
    };
    let sequence = u64::try_from(sequence)
        .map_err(|_| CustodyFault::SavePoint(format!("sequence {sequence} is below zero")))?;
    Ok(Some(crate::save_point::Stamp {
        run,
        sequence,
        turn,
    }))
}

/// The session's seated prefix as the `identity` ask serves it, read on the
/// live connection and on a scratch copy of an image alike.
fn identity_of(connection: &Connection, session: &str) -> Result<Vec<RecalledEvent>, CustodyFault> {
    {
        let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
        let mut events_query = connection
            .prepare_cached(
                "SELECT id, session, run, turn, kind, sequence FROM event
                 WHERE session = ?1 AND kind = 'message.system' AND turn IS NULL
                   AND run = (SELECT run FROM event
                              WHERE session = ?1 AND kind = 'message.system'
                                AND turn IS NULL
                              ORDER BY id DESC LIMIT 1)
                 ORDER BY id",
            )
            .map_err(fault)?;
        let rows: Vec<(i64, String, String, Option<String>, String, i64)> = events_query
            .query_map([session], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .map_err(fault)?
            .collect::<Result<_, _>>()
            .map_err(fault)?;
        let mut held = Vec::with_capacity(rows.len());
        for (id, session, run, turn, kind, sequence) in rows {
            let pairs = pairs_of(connection, id)?;
            held.push(RecalledEvent {
                session,
                run,
                turn,
                kind,
                sequence,
                pairs,
            });
        }
        Ok(held)
    }
}

/// The typed landing's tables, per `weaver-state-Spec` section 3: a message's
/// role and part count and its parts, a measurement's named readings and its
/// series. Each row keys on its event, and a table's absent row is a member
/// that did not land typed.
const TYPED_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS message (
         event_id INTEGER PRIMARY KEY REFERENCES event(id),
         role     TEXT,
         parts    INTEGER
     );
     CREATE TABLE IF NOT EXISTS part (
         event_id  INTEGER NOT NULL REFERENCES event(id),
         ordinal   INTEGER NOT NULL,
         block     TEXT NOT NULL,
         text      TEXT,
         name      TEXT,
         arguments TEXT,
         content   TEXT
     );
     CREATE TABLE IF NOT EXISTS measurement (
         event_id   INTEGER PRIMARY KEY REFERENCES event(id),
         perplexity REAL,
         entropies  INTEGER,
         surprisals INTEGER
     );
     CREATE TABLE IF NOT EXISTS series (
         event_id INTEGER NOT NULL REFERENCES event(id),
         member   TEXT NOT NULL,
         ordinal  INTEGER NOT NULL,
         value    REAL NOT NULL
     );
     CREATE INDEX IF NOT EXISTS part_event ON part (event_id, ordinal);
     CREATE INDEX IF NOT EXISTS series_event ON series (event_id, member, ordinal);";

/// **The store's `turn` table**, one row per turn (`weaver-state-Spec`
/// section 3, the operator's ruling of 2026-12-16 at 18:43 UTC): a store
/// table no schema file declares, its keys `(run, turn)`, landed with each
/// `turn.started` that carries `conversation`.
const TURN_TABLE: &str = "CREATE TABLE IF NOT EXISTS turn (
         run          TEXT NOT NULL,
         turn         TEXT NOT NULL,
         event_id     INTEGER NOT NULL REFERENCES event(id),
         channel      INTEGER,
         dialer       INTEGER,
         conversation TEXT,
         loop         TEXT,
         PRIMARY KEY (run, turn)
     );";

/// A `turn` row's values, read from its `turn.started`'s pairs.
#[derive(Debug, PartialEq)]
struct TurnRow {
    channel: Option<i64>,
    dialer: Option<i64>,
    conversation: Option<String>,
    loop_name: Option<String>,
}

/// **The `turn` row a distillate lands**, or `None` (`weaver-state-Spec`
/// section 3): only a `turn.started` that carries the `conversation` pair, its
/// marker that the table stood when it was written, lands one. `channel` is
/// `source.route`, `dialer` `source.dialer`, `conversation` the pair's string
/// or null, `loop` the `loop` pair's string; each is null where its pair is
/// absent, as on Loop 0's own turn. `source` and `loop` stand together or
/// not at all, since only Loop 0's own turn has neither. A pair that does not
/// read as its shape, or one of the two without the other, refuses the
/// distillate.
fn turn_row(distillate: &Distillate) -> Result<Option<TurnRow>, CustodyFault> {
    if distillate.kind != "turn.started" {
        return Ok(None);
    }
    let Some(conversation) = pair(distillate, "conversation") else {
        return Ok(None);
    };
    let refused = |what: &str| {
        CustodyFault::LandingRefused(format!("a turn.started whose {what} does not read"))
    };
    let conversation: Option<String> =
        serde_json::from_str(conversation).map_err(|_| refused("conversation"))?;
    if pair(distillate, "loop").is_some() != pair(distillate, "source").is_some() {
        return Err(refused("source and loop together"));
    }
    let loop_name: Option<String> = match pair(distillate, "loop") {
        None => None,
        Some(name) => Some(serde_json::from_str::<String>(name).map_err(|_| refused("loop"))?),
    };
    let (channel, dialer) = match pair(distillate, "source") {
        None => (None, None),
        Some(source) => {
            let source: serde_json::Value =
                serde_json::from_str(source).map_err(|_| refused("source"))?;
            let route = source
                .get("route")
                .and_then(serde_json::Value::as_u64)
                .and_then(|route| i64::try_from(route).ok())
                .ok_or_else(|| refused("source.route"))?;
            let dialer = source
                .get("dialer")
                .and_then(serde_json::Value::as_u64)
                .and_then(|dialer| u32::try_from(dialer).ok())
                .ok_or_else(|| refused("source.dialer"))?;
            (Some(route), Some(i64::from(dialer)))
        }
    };
    Ok(Some(TurnRow {
        channel,
        dialer,
        conversation,
        loop_name,
    }))
}

/// Land a `turn` row inside the caller's transaction. A turn already holding
/// its row, or a distillate with no turn, is refused by the table's keys.
fn land_turn(
    connection: &rusqlite::Connection,
    distillate: &Distillate,
    event_id: i64,
    turn: &TurnRow,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO turn (run, turn, event_id, channel, dialer, conversation, loop)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(rusqlite::params![
            distillate.run,
            distillate.turn,
            event_id,
            turn.channel,
            turn.dialer,
            turn.conversation,
            turn.loop_name
        ])?;
    Ok(())
}

/// **An adopted image grows as a first run's store does** (the operator's
/// ruling of 2026-10-08 on #99, N2): a deserialized database is SQLite's
/// in-memory file, capped at `SQLITE_MEMDB_DEFAULT_MAXSIZE`, one gibibyte,
/// which `open_in_memory`'s store never meets, so a restored run's landings
/// past it failed `SQLITE_FULL` and an index build near it refused the
/// restore. The cap is lifted to the largest the engine admits, so the save
/// point's bound in the snapshot stays the one ceiling, as on a first run.
fn lift_size_limit(connection: &Connection) -> Result<(), CustodyFault> {
    let mut limit: i64 = i64::MAX;
    // SAFETY: the handle is this live connection's, used on this thread for
    // the one call; `main` names its attached database; `limit` is the
    // `sqlite3_int64` the size-limit control reads and writes, alive across
    // the call.
    let code = unsafe {
        rusqlite::ffi::sqlite3_file_control(
            connection.handle(),
            c"main".as_ptr(),
            rusqlite::ffi::SQLITE_FCNTL_SIZE_LIMIT,
            (&mut limit as *mut i64).cast(),
        )
    };
    if code != rusqlite::ffi::SQLITE_OK || limit != i64::MAX {
        return Err(CustodyFault::SavePoint(format!(
            "the adopted image's size limit does not lift (code {code}, limit {limit})"
        )));
    }
    Ok(())
}

/// The adopted database's size limit, read without changing it.
// Test-only hook kept here (#118): beside `lift_size_limit`, whose call it mirrors.
#[cfg(test)]
fn size_limit(connection: &Connection) -> i64 {
    let mut limit: i64 = -1;
    // SAFETY: as in `lift_size_limit`; a negative argument reads the limit.
    unsafe {
        rusqlite::ffi::sqlite3_file_control(
            connection.handle(),
            c"main".as_ptr(),
            rusqlite::ffi::SQLITE_FCNTL_SIZE_LIMIT,
            (&mut limit as *mut i64).cast(),
        );
    }
    limit
}

/// **A refused landing is the schema's, a failed one the store's** (the #99
/// area 1 grade of N2): a constraint the schema stands, `SQLITE_CONSTRAINT`
/// (a `RAISE(ABORT)` trigger among them), refusing a distillate is the
/// designed outcome of `weaver-state-Spec` section 3 and answers
/// `LandingRefused`; anything else, the engine full or past its size limit,
/// an I/O fault or a damaged image, is a fault of the store and answers
/// `LandingFailed`.
fn landing_fault(e: rusqlite::Error) -> CustodyFault {
    match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ConstraintViolation) => {
            CustodyFault::LandingRefused(e.to_string())
        }
        _ => CustodyFault::LandingFailed(e.to_string()),
    }
}

/// Land one event's typed rows inside the caller's transaction.
fn land_typed(
    connection: &rusqlite::Connection,
    event_id: i64,
    typed: &Typed,
) -> rusqlite::Result<()> {
    if let Some(message) = &typed.message {
        connection
            .prepare_cached("INSERT INTO message (event_id, role, parts) VALUES (?1, ?2, ?3)")?
            .execute(rusqlite::params![event_id, message.role, message.parts])?;
    }
    for part in &typed.parts {
        connection
            .prepare_cached(
                "INSERT INTO part (event_id, ordinal, block, text, name, arguments, content)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(rusqlite::params![
                event_id,
                part.ordinal,
                part.block,
                part.text,
                part.name,
                part.arguments,
                part.content
            ])?;
    }
    if let Some(measurement) = &typed.measurement {
        connection
            .prepare_cached(
                "INSERT INTO measurement (event_id, perplexity, entropies, surprisals)
                 VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(rusqlite::params![
                event_id,
                measurement.perplexity,
                measurement.entropies,
                measurement.surprisals
            ])?;
    }
    for reading in &typed.series {
        connection
            .prepare_cached(
                "INSERT INTO series (event_id, member, ordinal, value) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(rusqlite::params![
                event_id,
                reading.member,
                reading.ordinal,
                reading.value
            ])?;
    }
    Ok(())
}

/// The typed rows one event holds.
fn typed_of(connection: &rusqlite::Connection, id: i64) -> rusqlite::Result<Typed> {
    use rusqlite::OptionalExtension;
    let message = connection
        .prepare_cached("SELECT role, parts FROM message WHERE event_id = ?1")?
        .query_row([id], |row| {
            Ok(MessageRow {
                role: row.get(0)?,
                parts: row.get(1)?,
            })
        })
        .optional()?;
    let parts = connection
        .prepare_cached(
            "SELECT ordinal, block, text, name, arguments, content FROM part
             WHERE event_id = ?1 ORDER BY ordinal",
        )?
        .query_map([id], |row| {
            Ok(PartRow {
                ordinal: row.get(0)?,
                block: row.get(1)?,
                text: row.get(2)?,
                name: row.get(3)?,
                arguments: row.get(4)?,
                content: row.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let measurement = connection
        .prepare_cached(
            "SELECT perplexity, entropies, surprisals FROM measurement WHERE event_id = ?1",
        )?
        .query_row([id], |row| {
            Ok(MeasurementRow {
                perplexity: row.get(0)?,
                entropies: row.get(1)?,
                surprisals: row.get(2)?,
            })
        })
        .optional()?;
    let series = connection
        .prepare_cached(
            "SELECT member, ordinal, value FROM series
             WHERE event_id = ?1 ORDER BY member, ordinal",
        )?
        .query_map([id], |row| {
            Ok(SeriesRow {
                member: row.get(0)?,
                ordinal: row.get(1)?,
                value: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Typed {
        message,
        parts,
        measurement,
        series,
    })
}

/// The pairs one event serves, its verbatim pairs beside its typed members
/// rendered back, per `weaver-state-Spec` section 4: every answer reads an
/// event through this and nothing else.
fn pairs_of(
    connection: &rusqlite::Connection,
    id: i64,
) -> Result<Vec<(String, String)>, CustodyFault> {
    let fault = |e: rusqlite::Error| CustodyFault::StoreUnavailable(e.to_string());
    let verbatim: Vec<(String, String)> = connection
        .prepare_cached("SELECT key, value FROM field WHERE event_id = ?1")
        .map_err(fault)?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(fault)?
        .collect::<Result<_, _>>()
        .map_err(fault)?;
    let typed = typed_of(connection, id).map_err(fault)?;
    served(verbatim, &typed).map_err(CustodyFault::StoreUnavailable)
}

/// Build the election's partial indexes on whatever holds the connection, the
/// store itself or an open transaction, so the preload path can run the build
/// inside the retirement's transaction while the first door's opener runs it
/// bare. The index name is the key path itself, hex-encoded, so a name can only
/// ever stand for one predicate: a positional name would let a later load's
/// differing election fall silently under `IF NOT EXISTS` on an earlier load's
/// name. The key is a bound-in literal within the WHERE, quoted through
/// sqlite's own quoting to keep a hostile key path from becoming SQL.
fn build_indexes(
    connection: &rusqlite::Connection,
    election: &Election,
) -> Result<(), CustodyFault> {
    for (_kind, keys) in &election.keys {
        for key in keys {
            let statement = elected_index_statement(key).replacen(
                "CREATE INDEX ",
                "CREATE INDEX IF NOT EXISTS ",
                1,
            );
            connection
                .execute(&statement, [])
                .map_err(|e| CustodyFault::StoreUnavailable(e.to_string()))?;
        }
    }
    Ok(())
}

/// Drop every index whose statement is exactly the election's generated
/// form, the exemption's own test, so what stands after the build is the
/// active election's set and never a union with the election of the load
/// that took the image.
fn drop_elected_indexes(connection: &rusqlite::Connection) -> Result<(), CustodyFault> {
    let fault = |e: rusqlite::Error| CustodyFault::SavePoint(e.to_string());
    let generated: Vec<String> = connection
        .prepare("SELECT name, sql FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL")
        .map_err(fault)?
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(fault)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(fault)?
        .into_iter()
        .filter(|(name, sql)| elected_index_form(name).as_deref() == Some(sql.as_str()))
        .map(|(name, _)| name)
        .collect();
    for name in generated {
        connection
            .execute(&format!("DROP INDEX {}", quoted_identifier(&name)), [])
            .map_err(fault)?;
    }
    Ok(())
}

/// A name as a double-quoted SQL identifier, sqlite's own doubling rule.
fn quoted_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// An elected index's name: the key path, hex-encoded, under the prefix.
fn elected_index_name(key: &str) -> String {
    use std::fmt::Write;
    let mut name = String::with_capacity(ELECTED_PREFIX.len() + key.len() * 2);
    name.push_str(ELECTED_PREFIX);
    for byte in key.bytes() {
        let _ = write!(name, "{byte:02x}");
    }
    name
}

const ELECTED_PREFIX: &str = "field_elected_";

/// The election's generated statement for one key path, as the catalog
/// stores it: the engine keeps the statement text and drops the `IF NOT
/// EXISTS` clause, so this is the one form an exempt index may carry.
fn elected_index_statement(key: &str) -> String {
    format!(
        "CREATE INDEX {} ON field (key, value) WHERE key = {}",
        elected_index_name(key),
        quoted(key)
    )
}

/// The generated form an index of this name would carry, derived from the
/// name alone, or nothing where the name is not an elected index's: the
/// prefix, then the key path in hex that decodes to UTF-8.
fn elected_index_form(name: &str) -> Option<String> {
    let hex = name.strip_prefix(ELECTED_PREFIX)?;
    if hex.len() % 2 != 0 {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).ok())
        .collect();
    let key = String::from_utf8(bytes?).ok()?;
    Some(elected_index_statement(&key))
}

/// A string as a single-quoted SQL literal, sqlite's own doubling rule.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

// Whole-image judgments on this thread, for the test that holds a restore
// to one.
// Test-only hook kept here (#118): the counter the production path above increments.
#[cfg(test)]
thread_local! {
    static JUDGED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests;
