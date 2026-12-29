//! **`seed`, the system prompt entered into state**, per `weaver-admin-Spec`
//! section 4 (the prompt and the save points), on the operator's ruling of
//! 2026-12-02: the frame on standard input judged, the agent judged, the locks
//! taken and the room recovered as a load takes and recovers them, the copy
//! laid in `prompts/`, one run stood under the `Seeding` binding with no gate,
//! no SPU and no loop, its clean leave published, and `PromptSeeded`. Under
//! the state form (the operator's ruling of 2026-12-10) the frame's object
//! carries the prompt and named entries, the run writes each entry and reads
//! it back, and the answer is `StateSeeded`.
//!
//! The dormant foundation module named `seed` (`seed.rs`, ADMIN-SEED of
//! `weaver-admin-Spec-amendment`) is a different verb and is not reached from
//! here (the planning seat's decision of 2026-12-04, #734).

use std::collections::{BTreeMap, HashMap};

use weaver_types::{AgentName, LifecycleAnswer, LifecycleRefusal, PromptInput};

use crate::loop_folder;
use crate::prompts;
use crate::save_points;
use crate::{ServiceConfig, Standing, inventory};

/// The state seam's answer bound and the identity answer's fixed costs, as
/// the harness holds them (`weaver-coordinator-state-contract` section 3;
/// `weaver-coordinator` `state.rs`): one megabyte for the frame, 64 octets for the
/// frame's own text and 128 for each entry's envelope. Admin links no harness
/// crate, so the numbers are written here and a test pins them.
const ANSWER_BOUND_BYTES: usize = 1024 * 1024;
const ANSWER_FRAME_BYTES: usize = 64;
const ENVELOPE_BYTES: usize = 128;

/// **The one `system` message the `Seeding` run enters, rendered as the
/// harness renders it**: `{"role":"system","content":[{"type":"text","text":
/// ...}]}`, the text as a JSON string. A test pins the shape against the
/// harness's own.
pub(crate) fn rendered_message(text: &str) -> usize {
    serde_json::json!({
        "role": "system",
        "content": [{"type": "text", "text": text}],
    })
    .to_string()
    .len()
}

/// A name's length as the member renders it inside its quotes.
fn rendered_name(name: &str) -> usize {
    serde_json::to_string(name).map_or(name.len(), |json| json.len() - 2)
}

/// **Whether the prompt's `identity` answer stays within the seam's bound**
/// (Spec section 4, step 2): the message's rendering, the session's and the
/// run's names and the envelope, with the frame's own text. The run is named
/// by a reference of the length every minted one has.
pub(crate) fn identity_fits(text: &str, session: &str, run: &str) -> bool {
    rendered_message(text)
        .saturating_add(rendered_name(session))
        .saturating_add(rendered_name(run))
        .saturating_add(ENVELOPE_BYTES)
        .saturating_add(ANSWER_FRAME_BYTES)
        <= ANSWER_BOUND_BYTES
}

/// **The inventory a `Seeding` run stands on** (Spec section 4, steps 2 and
/// 5): the binding becomes `Seeding` with the prompt's text, or none in the
/// tables form, and no loop, no shell and no lineage ride the enter; the
/// tables form's lineage is set once the save point is selected. Every inventory carries the state
/// member that will hold the prompt, `none` having retired at the parse.
pub(crate) fn seeding_inventory(
    inventory: &mut inventory::Inventory,
    prompt: Option<&str>,
    entries: Option<&weaver_types::SeedEntries>,
) {
    inventory.binding = weaver_types::EnterBinding::Seeding {
        prompt: prompt.map(str::to_string),
        entries: entries.cloned(),
    };
    inventory.wires = None;
    inventory.loops = Vec::new();
    inventory.shell = None;
    inventory.lineage = None;
}

/// **Step 2's two judgments of the prompt against the judged agent**, before
/// any lock and with nothing written (Spec section 4, step 2): its
/// `identity` answer within the state seam's bound, and the widest enter
/// that carries it, beside the declaration, within one coordination envelope
/// (#743), the backstop for a declaration large enough to carry the enter
/// past it. Where the escaped bound holds, the identity bound cannot be
/// reached; it stays as the seam's own. Then each entry naming a declared
/// table is judged as its rows ([`judge_table_entries`]).
pub(crate) fn judge_seeding(
    config: &ServiceConfig,
    agent: &AgentName,
    judged: &inventory::Inventory,
    text: &str,
    entries: Option<&StateEntries>,
    word: InstallWord,
) -> Result<(), LifecycleRefusal> {
    let verb = word.spelled();
    let probe =
        crate::channel::mint_run_reference(&agent.0).ok_or(LifecycleRefusal::BoundaryUnverified)?;
    if !identity_fits(text, &judged.config.session.0, &probe.0) {
        diag!(
            "weaver-admin: {verb}: the prompt's identity answer would pass the state seam's bound of {ANSWER_BOUND_BYTES} octets"
        );
        return Err(LifecycleRefusal::PromptRefused {
            cause: PromptInput::Identity,
        });
    }
    let (size, fits) = crate::seeding_enter_fits(config, agent, judged)?;
    if !fits {
        diag!(
            "weaver-admin: {verb}: the enter carrying this prompt and the declaration would be {size} bytes, past one envelope's {}",
            weaver_types::MAX_ENVELOPE_BYTES
        );
        return Err(LifecycleRefusal::PromptRefused {
            cause: PromptInput::Frame,
        });
    }
    // **Then each entry naming a declared table, as its rows** (Spec section
    // 4, step 2), here so both judgments of the seed, before the invocation
    // lock and on the inventory taken under the run lock, make it.
    judge_table_entries(judged, entries, word, || crate::agent_principal(agent))
}

/// **The agent's own principal**, which no route may name
/// (`state-management-spec-15` VB-ROUTE): its uid, and every group that uid
/// holds, its primary gid included, as the gate counts a dialer's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentPrincipal {
    pub uid: u32,
    pub gids: Vec<u32>,
}

/// **A check of the tables refuses `TablesRefused`** naming the table, the
/// row's place among that table's rows across its parts, the check and its
/// column (`weaver-admin-operator-contract` section 8.16, on the planning
/// seat's answer of 2026-12-17 that `install-state` refuses so).
fn tables_refused(
    word: InstallWord,
    table: &str,
    row: Option<usize>,
    check: weaver_types::TablesCheck,
) -> LifecycleRefusal {
    diag!(
        "weaver-admin: {}: the table {} fails the check {} at {}",
        word.spelled(),
        weaver_types::write_grammar::quoted(table),
        check.wire_name(),
        row.map_or("the table whole".to_string(), |row| format!("row {row}"))
    );
    LifecycleRefusal::TablesRefused {
        cause: weaver_types::TablesInput::Check,
        table: Some(table.to_string()),
        row: row.map(|row| row as u64),
        check: Some(check.wire_name().to_string()),
        column: check.column().map(str::to_string),
    }
}

/// **Each entry whose key names a table of the laid schema, or one of its
/// parts, judged as that table's rows** (Spec section 4, step 2), after the
/// agent and the prompt's identity and before any lock, on the operator's
/// rulings of 2026-12-11 that Install state sends each table as one entry and
/// of 2026-12-14 that a table too large for one crosses as parts. **The key
/// alone decides**: an entry whose key names no table and is no part was
/// judged by step 1 alone and lands as before. A part's number is judged, part
/// N standing only where part N - 1 stands earlier in the entries, and no key
/// value stands in two parts of one table. On the operator's pick of
/// 2026-12-15 a split table's first part states its count, and the parts are
/// judged against it: a part missing, a part extra, or a count that is no
/// split table's refuses. A key naming a rule's table refuses whatever it
/// holds. One out of these rules refuses `PromptRefused`
/// naming `entries`, as step 1's entries refuse, saying why on standard
/// error.
pub(crate) fn judge_table_entries(
    judged: &inventory::Inventory,
    entries: Option<&StateEntries>,
    word: InstallWord,
    principal: impl FnOnce() -> Result<AgentPrincipal, LifecycleRefusal>,
) -> Result<(), LifecycleRefusal> {
    table_entries(judged, entries, word, principal).map_err(|fault| match fault {
        EntriesFault::Entry { key, why } => {
            diag!(
                "weaver-admin: {}: the entry {} is not the rows of the table it names: {why}",
                word.spelled(),
                weaver_types::write_grammar::quoted(&key)
            );
            LifecycleRefusal::PromptRefused {
                cause: PromptInput::Entries,
            }
        }
        EntriesFault::Refused(refusal) => refusal,
    })
}

/// **Why a table's entries did not judge**: an entry out of the rules for a
/// table's rows and parts, named by its key and why, which each verb refuses
/// in its own words, or a refusal already its own (a check's, the
/// principal's).
#[derive(Debug)]
pub(crate) enum EntriesFault {
    Entry { key: String, why: String },
    Refused(LifecycleRefusal),
}

/// [`judge_table_entries`]' judgment, its entry faults left for the caller
/// to word.
pub(crate) fn table_entries(
    judged: &inventory::Inventory,
    entries: Option<&StateEntries>,
    word: InstallWord,
    principal: impl FnOnce() -> Result<AgentPrincipal, LifecycleRefusal>,
) -> Result<(), EntriesFault> {
    let (Some(schema), Some(entries)) = (judged.schema.as_ref(), entries) else {
        return Ok(());
    };
    let refuse = |key: &str, why: &str| EntriesFault::Entry {
        key: key.to_string(),
        why: why.to_string(),
    };
    let mut met: HashMap<&str, Met> = HashMap::new();
    for entry in &entries.entries {
        let declared = |name: &str| schema.table.iter().any(|table| table.name == name);
        let ruled = |name: &str| schema.rule.iter().any(|rule| rule.table == name);
        let judged_entry = match weaver_types::table_part(&entry.key, declared) {
            weaver_types::TablePart::None => continue,
            // **No install fills a rule's table**, in no part and with no
            // row (`state-management-spec-16` TF-ROW): the rules alone write
            // it, each row naming the event it came from.
            weaver_types::TablePart::Malformed { table }
            | weaver_types::TablePart::Part { table, .. }
                if ruled(table) =>
            {
                Err(format!(
                    "a rule fills {}, which no install does",
                    weaver_types::write_grammar::quoted(table)
                ))
            }
            weaver_types::TablePart::Malformed { table } => Err(format!(
                "it is no part of {}: a part's number is 2 or more, in decimal with no leading zero",
                weaver_types::write_grammar::quoted(table)
            )),
            weaver_types::TablePart::Part { table, number } => {
                part_rows(schema, &mut met, table, number, &entry.spelling)
            }
        };
        if let Err(why) = judged_entry {
            return Err(refuse(&entry.key, &why));
        }
    }
    // **A part missing**: the first part states more parts than stand.
    for table in &schema.table {
        if let Some(Met {
            last,
            stated: Some(stated),
            ..
        }) = met.get(table.name.as_str())
            && u64::from(*last) < *stated
        {
            return Err(refuse(
                &table.name,
                &format!(
                    "its first part states {stated} parts, and {last} stand, so a part is missing"
                ),
            ));
        }
    }
    // **A row of a table some named append or prepared write names carries `origin`
    // `operator`** (`state-management-spec-15` VB-APPEND, the planning
    // seat's answer of 2026-12-17): absent, empty or any other value
    // refuses. The bytes are carried as sent, so admin never writes it in.
    let operator = serde_json::Value::String("operator".into());
    for table in &schema.table {
        if !schema
            .append
            .iter()
            .any(|append| append.table == table.name)
            && !schema.write.iter().any(|write| write.table == table.name)
        {
            continue;
        }
        let Some(held) = met.get(table.name.as_str()) else {
            continue;
        };
        if let Some(row) = held
            .rows
            .iter()
            .position(|row| row.get("origin") != Some(&operator))
        {
            return Err(EntriesFault::Refused(tables_refused(
                word,
                &table.name,
                Some(row),
                weaver_types::TablesCheck::Origin,
            )));
        }
    }
    // **The nine tables' rows pass the floor's checks** at the laying
    // (`state-management-spec-15` sections 1, 2, 3, 4 and 7, and the
    // `tools` digests), each table's rows across its parts in order, so a
    // refusal's `row` counts across them. The agent's account is read only
    // where an install carries one of them.
    let rows: BTreeMap<String, Vec<weaver_types::TableRow>> = met
        .iter()
        .filter(|(name, _)| weaver_types::fixed_table(name).is_some())
        .map(|(name, held)| (name.to_string(), held.rows.clone()))
        .collect();
    if rows.is_empty() {
        return Ok(());
    }
    let principal = principal().map_err(EntriesFault::Refused)?;
    let under = weaver_types::TablesUnderCheck {
        schema,
        rows: &rows,
        agent_uid: principal.uid,
        agent_groups: &principal.gids,
        occasion: weaver_types::Occasion::Laying,
    };
    weaver_types::check_tables(&under, &|bytes| loop_folder::hex_digest(bytes)).map_err(|refused| {
        EntriesFault::Refused(tables_refused(
            word,
            refused.table,
            refused.row,
            refused.check,
        ))
    })
}

/// **One declared table, as its parts are met**: the number of its last part,
/// the count its first part states, and every key value its parts hold.
#[derive(Default)]
struct Met {
    last: u32,
    stated: Option<u64>,
    held: Vec<serde_json::Value>,
    /// The table's rows, its parts' in order.
    rows: Vec<weaver_types::TableRow>,
}

/// **One part of a declared table, judged against the parts before it**:
/// part `number` follows part `number - 1`, its rows are the table's, and
/// none holds a key value an earlier part of the table holds. The first part
/// of a split table states the count, 2 or more, and a table in one entry
/// states none. A later part stands only where the first part's count
/// reaches it, and states no count itself.
fn part_rows<'s>(
    schema: &weaver_types::SchemaFile,
    met: &mut HashMap<&'s str, Met>,
    table: &'s str,
    number: u32,
    spelling: &str,
) -> Result<(), String> {
    let Some(declared) = schema.table.iter().find(|declared| declared.name == table) else {
        return Err(format!("{table:?} is no declared table"));
    };
    let Met {
        last,
        stated,
        held,
        rows,
    } = met.entry(table).or_default();
    if number != *last + 1 {
        return Err(format!(
            "it is part {number} of {table:?}, and part {} stands nowhere before it",
            number - 1
        ));
    }
    let spelled = weaver_types::part_spelling(spelling)?;
    if number == 1 {
        if let Some(count) = spelled.parts
            && count < 2
        {
            return Err(format!(
                "its count, {count}, is no split table's: a split table has 2 parts or more, and a table in one entry states no count"
            ));
        }
        *stated = spelled.parts;
    } else {
        if spelled.parts.is_some() {
            return Err("a part after the first states no count".into());
        }
        match *stated {
            None => {
                return Err(format!(
                    "the first part of {table:?} states no count, so it has no part {number}"
                ));
            }
            Some(count) if u64::from(number) > count => {
                return Err(format!(
                    "it is part {number} of {table:?}, whose first part states {count} parts, so it is extra"
                ));
            }
            Some(_) => {}
        }
    }
    let keys = table_rows(declared, spelled.rows)?;
    if let Some(index) = keys.iter().position(|key| held.contains(key)) {
        return Err(format!(
            "row {index} holds a key value an earlier part of {table:?} holds"
        ));
    }
    held.extend(keys);
    // The rows judged above are an array of objects, so each reads as one.
    let parsed: Vec<serde_json::Value> =
        serde_json::from_str(spelled.rows).map_err(|_| "it does not read as JSON".to_string())?;
    rows.extend(parsed.into_iter().filter_map(|row| match row {
        serde_json::Value::Object(row) => Some(row),
        _ => None,
    }));
    *last = number;
    Ok(())
}

/// **A declared table's rows** (Spec section 4, step 2): a JSON array of
/// objects, one per row, an empty array the table with no row. Each object
/// holds only the table's columns, each at most once (the write grammar
/// refused a member named twice), with every `required` column, the key
/// column among them by the schema grammar, present and not `null`; a value present is of its column's type,
/// an `integer` within the engine's range, -2^63 to 2^63 - 1, a `boolean`
/// `true` or `false`, a `text` a string and a `json` any value; a column not
/// required may be absent or `null`; no two rows hold the same key value, a
/// key of two columns being its two values together. Answers the rows' key
/// values, in the rows' order.
pub(crate) fn table_rows(
    table: &weaver_types::DeclaredTable,
    spelling: &str,
) -> Result<Vec<serde_json::Value>, String> {
    use weaver_types::ColumnType;
    let value: serde_json::Value =
        serde_json::from_str(spelling).map_err(|_| "it does not read as JSON".to_string())?;
    let serde_json::Value::Array(rows) = value else {
        return Err("it is not an array of rows".into());
    };
    let mut keys: Vec<serde_json::Value> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let serde_json::Value::Object(row) = row else {
            return Err(format!("row {index} is not an object"));
        };
        if let Some(name) = row
            .keys()
            .find(|name| !table.column.iter().any(|column| &column.name == *name))
        {
            return Err(format!("row {index} holds {name:?}, which is no column"));
        }
        for column in &table.column {
            let held = row.get(&column.name).filter(|value| !value.is_null());
            let Some(held) = held else {
                // The grammar holds the key column required, so the key is
                // judged here with every required column.
                if column.required {
                    return Err(format!("row {index} holds no value for {:?}", column.name));
                }
                continue;
            };
            let typed = match column.column_type {
                ColumnType::Integer => held.as_i64().is_some(),
                ColumnType::Boolean => held.is_boolean(),
                ColumnType::Text => held.is_string(),
                ColumnType::Json => true,
            };
            if !typed {
                return Err(format!(
                    "row {index}'s {:?} is not of its column's type",
                    column.name
                ));
            }
        }
        // A key of two columns is its two values together, in the order the
        // file names them.
        let key = match &table.key {
            weaver_types::TableKey::One(column) => row[column].clone(),
            weaver_types::TableKey::Two([a, b]) => {
                serde_json::Value::Array(vec![row[a].clone(), row[b].clone()])
            }
        };
        if keys.contains(&key) {
            return Err(format!("row {index} repeats a key value"));
        }
        keys.push(key);
    }
    Ok(keys)
}

/// **A state-form seed's entries, judged** (Spec section 4, step 1): the
/// entries in write order, their canonical form, and the digest and count the
/// enter names the memfd by.
#[derive(Debug, Clone)]
pub(crate) struct StateEntries {
    pub entries: Vec<weaver_types::write_grammar::SeedEntry>,
    pub canonical: String,
    pub named: weaver_types::SeedEntries,
}

impl StateEntries {
    pub(crate) fn of(entries: Vec<weaver_types::write_grammar::SeedEntry>) -> Self {
        let canonical = weaver_types::write_grammar::canonical_form(&entries);
        let named = weaver_types::SeedEntries {
            sha256: loop_folder::hex_digest(canonical.as_bytes()),
            count: entries.len() as u64,
        };
        Self {
            entries,
            canonical,
            named,
        }
    }

    /// `StateSeeded`'s `entries`: each entry's key, its spelling's sha256
    /// and byte count, in write order.
    fn seeded(&self) -> Vec<weaver_types::SeededEntry> {
        self.entries
            .iter()
            .map(|entry| weaver_types::SeededEntry {
                key: entry.key.clone(),
                sha256: loop_folder::hex_digest(entry.spelling.as_bytes()),
                bytes: entry.spelling.len() as u64,
            })
            .collect()
    }
}

/// **The word an install was asked by**: `install-state`, or `seed`, its
/// alias while the service speaks version 8 (`weaver-admin-Spec` section 4).
/// The verb is one: the word names the line in the records, the lock's
/// holder and the diagnostics, so each says which line ran.
/// **`install-tables`** is the second verb that stands a `Seeding` run, in its
/// tables form (`weaver-admin-operator-contract` section 8.18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallWord {
    InstallState,
    Seed,
    InstallTables,
}

impl InstallWord {
    /// The word as the command line spells it.
    pub(crate) fn spelled(self) -> &'static str {
        match self {
            InstallWord::InstallState => "install-state",
            InstallWord::Seed => "seed",
            InstallWord::InstallTables => "install-tables",
        }
    }

    /// The verb the invocation lock's holder records.
    pub(crate) fn holder(self) -> crate::verb_table::HolderVerb {
        match self {
            InstallWord::InstallState => crate::verb_table::HolderVerb::InstallState,
            InstallWord::Seed => crate::verb_table::HolderVerb::Seed,
            InstallWord::InstallTables => crate::verb_table::HolderVerb::InstallTables,
        }
    }
}

/// The frame's causes as `seed` names them.
fn prompt_input(cause: crate::loop_folder::FrameFault) -> PromptInput {
    match cause {
        crate::loop_folder::FrameFault::Frame => PromptInput::Frame,
        crate::loop_folder::FrameFault::Digest => PromptInput::Digest,
        crate::loop_folder::FrameFault::Encoding => PromptInput::Encoding,
    }
}

/// **`seed`**, per Spec section 4, steps 1 to 7. `laid` is set to the copy's
/// digest and size once the copy stands, for the `admin.log` line, and under
/// the state form `entries_laid` to the entries' digest and count with it.
pub(crate) fn seed(
    config: &ServiceConfig,
    agent: &AgentName,
    word: InstallWord,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
    entries_laid: &mut Option<weaver_types::SeedEntries>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let verb = word.spelled();
    let refused = |cause: PromptInput| LifecycleRefusal::PromptRefused { cause };
    // Step 1: the frame, before any lock, in either form.
    let (frame, form) = loop_folder::read_seed_frame(input, prompts::PROMPT_BOUND)
        .map_err(|cause| refused(prompt_input(cause)))?;
    // **The state form's object is read in its shape** (step 1): the
    // object, then the prompt judged as the prompt form's text, then the
    // entries. The copy is the prompt's text alone, named by its own sha256.
    let (copy, entries) = match form {
        loop_folder::SeedForm::Prompt => (frame, None),
        loop_folder::SeedForm::State => {
            let (prompt, entries) = weaver_types::write_grammar::read_state_form(&frame.bytes)
                .map_err(|why| {
                    diag!("weaver-admin: {verb}: the state form's object: {why}");
                    refused(PromptInput::Frame)
                })?;
            let copy = loop_folder::Frame {
                sha256: loop_folder::hex_digest(prompt.as_bytes()),
                bytes: prompt.into_bytes(),
            };
            (copy, Some(entries))
        }
    };
    let text = std::str::from_utf8(&copy.bytes)
        .map_err(|_| refused(PromptInput::Encoding))?
        .to_string();
    // **No control character but tab, line feed and carriage return**, and
    // **the escaped form within its bound** (#743, Spec section 4, step 1):
    // the bound counts the prompt as the enter carries it.
    if let Some(c) = text.chars().find(|c| !weaver_types::prompt_admits(*c)) {
        diag!(
            "weaver-admin: {verb}: the prompt holds the control character U+{:04X}; only tab, line feed and carriage return are admitted",
            c as u32
        );
        return Err(refused(PromptInput::Encoding));
    }
    let escaped = weaver_types::prompt_escaped_length(&text);
    if escaped > weaver_types::PROMPT_ESCAPED_BOUND {
        diag!(
            "weaver-admin: {verb}: the prompt is {escaped} bytes escaped, past {}",
            weaver_types::PROMPT_ESCAPED_BOUND
        );
        return Err(refused(PromptInput::Frame));
    }
    let entries = entries
        .map(|judged| {
            judged.map(StateEntries::of).map_err(|why| {
                diag!("weaver-admin: {verb}: the state form's entries: {why}");
                refused(PromptInput::Entries)
            })
        })
        .transpose()?;
    let named = entries.as_ref().map(|entries| &entries.named);
    // Step 2: the agent judged as the load's inventory judges it, the loop
    // excepted, still before any lock. The identity cost needs the
    // declaration's session, so it is judged here, after the agent and before
    // the locks.
    let judged = crate::take_inventory_seeding(config, agent, Some((Some(&text), named)))?;
    judge_seeding(config, agent, &judged, &text, entries.as_ref(), word)?;
    // Step 3: the invocation lock; the run lock and the recovery are the
    // load's, taken inside the start step below, which lays the copy (step
    // 4) once the room is recovered.
    let _invocation = crate::start::take_invocation_lock(&config.run_directory(), word.holder())?;
    let mut standing = Standing::default();
    let seeding = crate::Seeding {
        frame: Some(&copy),
        text: Some(&text),
        entries: entries.as_ref(),
        word,
    };
    let loaded = crate::run_load(config, agent, &mut standing, Some(&seeding), laid);
    if laid.is_some() {
        *entries_laid = named.cloned();
    }
    if let Err(refusal) = loaded {
        let (account, contained) = crate::roll_back_as(config, verb, &mut standing);
        if !account.is_empty() {
            crate::record(config, verb, &format!("rolled back: {account}"));
        }
        return Err(contained.err().unwrap_or(refusal));
    }
    // Steps 6 and 7: this invocation's copy of the run lock let go, the
    // clean leave, published, and the answer.
    let report = crate::leave_letting_go(config, standing, crate::UNLOAD_BOUNDS, word)?;
    // The record settles here, the invocation lock still held.
    crate::conversations::settle_answered(
        config,
        answer_of(
            config,
            word,
            save_points::ROOT,
            &copy,
            entries.as_ref(),
            report,
        ),
    )
}

/// **The answer once the leave concluded**: the `Seeding` run's save point
/// stands in the manifest, found by its digest, holding this prompt and, under
/// the state form, these entries, and `PromptSeeded` or `StateSeeded` names it
/// by its published name. A `Left` with no save point, or one whose prompt
/// or entries are not this seed's, is no seed. `frame` is the copy, the
/// prompt's text and its own digest. `owner` is the manifest's, root's in
/// production.
fn answer_of(
    config: &ServiceConfig,
    word: InstallWord,
    owner: save_points::Owner,
    frame: &loop_folder::Frame,
    entries: Option<&StateEntries>,
    report: Option<weaver_types::SavePointReport>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let verb = word.spelled();
    let named = entries.map(|entries| entries.named.clone());
    let not_published = LifecycleRefusal::SavePointNotTaken {
        missed: weaver_types::SavePointLeg::Published,
    };
    let Some(report) = report else {
        diag!(
            "weaver-admin: {verb}: the Seeding run left with no save point, so nothing new is published"
        );
        crate::record(config, verb, "refused: the run left with no save point");
        return Err(not_published);
    };
    if report.prompt != weaver_types::HeldPrompt::One(frame.sha256.clone()) {
        diag!(
            "weaver-admin: {verb}: the Seeding run's save point {} reports the prompt {:?}, not {}; it is published and is now the latest, so the next load seats what it holds",
            report.name,
            report.prompt,
            frame.sha256
        );
        crate::record(
            config,
            verb,
            &format!(
                "refused: the save point {} does not hold the seeded prompt, and is published as the latest",
                report.name
            ),
        );
        return Err(LifecycleRefusal::Malformed);
    }
    if report.entries != named {
        diag!(
            "weaver-admin: {verb}: the Seeding run's save point {} reports the entries {:?}, not {:?}; it is published and is now the latest, so the next load holds what it holds",
            report.name,
            report.entries,
            named
        );
        crate::record(
            config,
            verb,
            &format!(
                "refused: the save point {} does not hold the seeded entries, and is published as the latest",
                report.name
            ),
        );
        return Err(LifecycleRefusal::Malformed);
    }
    let lines = save_points::read_manifest(config.save_points_fd()?, owner)?;
    let Some(line) = save_points::line_of(&lines, &report).filter(|line| {
        line.prompt == save_points::LinePrompt::Digest(frame.sha256.clone())
            && line.entries == named
    }) else {
        diag!(
            "weaver-admin: {verb}: the save point {} is not on the manifest holding the prompt",
            report.name
        );
        crate::record(
            config,
            verb,
            &format!("refused: the save point {} is not published", report.name),
        );
        return Err(not_published);
    };
    let save_point = line.name.clone();
    Ok(match entries {
        None => LifecycleAnswer::PromptSeeded {
            sha256: frame.sha256.clone(),
            bytes: frame.bytes.len() as u64,
            save_point,
        },
        Some(entries) => LifecycleAnswer::StateSeeded {
            sha256: frame.sha256.clone(),
            bytes: frame.bytes.len() as u64,
            save_point,
            entries: entries.seeded(),
        },
    })
}

#[cfg(test)]
pub(crate) mod tests;
