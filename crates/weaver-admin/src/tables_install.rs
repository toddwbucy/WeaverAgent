//! **`install-tables`, the nine tables installed alone**, per
//! `weaver-admin-Spec` section 4 (the nine tables) and
//! `weaver-admin-operator-contract` section 8.18, on the operator's ruling of
//! 2026-12-16 (OPEN-10): the frame on standard input judged, the declaration
//! and the laid schema read, the entries and their rows judged and checked,
//! all before any lock; then the locks, the same judgment under the run lock,
//! the room recovered, the latest save point selected, one `Seeding` run of
//! the tables form stood restoring it, its clean leave published, and
//! `TablesInstalled`. The rest of the agent's state, its prompt included,
//! stays as the restored save point holds it.

use weaver_types::write_grammar::{EntriesBreak, StateEntriesBreak};
use weaver_types::{
    AgentName, FIXED_TABLES, LifecycleAnswer, LifecycleRefusal, TablePart, TablesInput,
};

use crate::prompt_seed::{EntriesFault, InstallWord, StateEntries};
use crate::{ServiceConfig, Standing, inventory, loop_folder, save_points};

const WORD: InstallWord = InstallWord::InstallTables;

/// `TablesRefused` naming `cause`, and `table` where the fault is one of the
/// nine's (the planning seat's answer of 2026-12-17).
fn refused(cause: TablesInput, table: Option<&str>) -> LifecycleRefusal {
    LifecycleRefusal::TablesRefused {
        cause,
        table: table.map(str::to_string),
        row: None,
        check: None,
        column: None,
    }
}

/// The table of the nine an entry's key names, as itself or one of its
/// parts, or none where it names none of them.
fn table_of(key: &str) -> Option<&str> {
    match weaver_types::table_part(key, |name| weaver_types::fixed_table(name).is_some()) {
        TablePart::None => None,
        TablePart::Part { table, .. } | TablePart::Malformed { table } => Some(table),
    }
}

/// **The index of the entry a break names**, where it names one: an entry
/// that does not read strictly, or one out of its shape, its key, its value
/// or named twice. A break of the whole array names none.
fn broken_at(why: &StateEntriesBreak) -> Option<usize> {
    match why {
        StateEntriesBreak::Entry(at, _)
        | StateEntriesBreak::Entries(
            EntriesBreak::Shape(at)
            | EntriesBreak::Key(at)
            | EntriesBreak::Value(at, _)
            | EntriesBreak::KeyTwice(at),
        ) => Some(*at),
        StateEntriesBreak::Entries(_) => None,
    }
}

/// **The table of the entry at `at`**, read leniently from the frame's
/// object, so a refused entry names the table its key names (section 8.18,
/// step 1): absent where the entry holds no string `key`, or its key names
/// none of the nine nor `queries`.
fn table_at(bytes: &[u8], at: usize) -> Option<&'static str> {
    let object: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let key = object.get("entries")?.get(at)?.get("key")?.as_str()?;
    let table = table_of(key)?;
    FIXED_TABLES
        .iter()
        .map(|fixed| fixed.name)
        .find(|name| *name == table)
}

/// **`install-tables`**, per section 8.18's order, steps 1 to 6. `entries_laid`
/// is set to the entries' digest and count once the run stands, for the
/// `admin.log` line.
pub(crate) fn install(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
    entries_laid: &mut Option<weaver_types::SeedEntries>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let verb = WORD.spelled();
    // Step 1, before any lock: the frame, then its object's shape.
    let frame = loop_folder::read_tables_frame(input).map_err(|cause| {
        let cause = match cause {
            loop_folder::FrameFault::Frame => TablesInput::Frame,
            loop_folder::FrameFault::Digest => TablesInput::Digest,
            loop_folder::FrameFault::Encoding => TablesInput::Encoding,
        };
        diag!("weaver-admin: {verb}: the frame on standard input does not judge ({cause:?})");
        refused(cause, None)
    })?;
    let read = weaver_types::write_grammar::read_tables_form(&frame.bytes).map_err(|why| {
        diag!("weaver-admin: {verb}: the frame's object: {why}");
        refused(TablesInput::Frame, None)
    })?;
    // The declaration and the laid schema, judged as the load's inventory
    // judges them, the loop excepted; then the entries, their rows and the
    // checks.
    let judged = crate::take_inventory_seeding(config, agent, Some((None, None)))?;
    declared(&judged)?;
    let entries = read.map(StateEntries::of).map_err(|why| {
        diag!("weaver-admin: {verb}: the entries: {why}");
        refused(
            TablesInput::Entries,
            broken_at(&why).and_then(|at| table_at(&frame.bytes, at)),
        )
    })?;
    judge(agent, &judged, Some(&entries))?;
    // Step 2: the invocation lock; the run lock, the judgment under it, the
    // recovery and the selection are the load's, taken inside the start step.
    let _invocation = crate::start::take_invocation_lock(&config.run_directory(), WORD.holder())?;
    let mut standing = Standing::default();
    let seeding = crate::Seeding {
        frame: None,
        text: None,
        entries: Some(&entries),
        word: WORD,
    };
    let loaded = crate::run_load(config, agent, &mut standing, Some(&seeding), &mut None);
    if loaded.is_ok() {
        *entries_laid = Some(entries.named.clone());
    }
    if let Err(refusal) = loaded {
        let (account, contained) = crate::roll_back_as(config, verb, &mut standing);
        if !account.is_empty() {
            crate::record(config, verb, &format!("rolled back: {account}"));
        }
        return Err(contained.err().unwrap_or(refusal));
    }
    let source = standing.restored_prompt.clone();
    // Steps 5 and 6: the clean leave, published, and the answer.
    let report = crate::leave_letting_go(config, standing, crate::UNLOAD_BOUNDS, WORD)?;
    // The record settles here, the invocation lock still held.
    crate::conversations::settle_answered(
        config,
        answer_of(
            config,
            save_points::ROOT,
            &frame,
            &entries,
            source.as_ref(),
            report,
        ),
    )
}

/// **The laid schema declares `routes`**, or the install refuses
/// `ConfigInvalid` naming `state-schema` (section 8.18, step 1): every laid
/// schema declares it, and an agent laid before it lays one that does first.
fn declared(judged: &inventory::Inventory) -> Result<&weaver_types::SchemaFile, LifecycleRefusal> {
    match judged.schema.as_ref() {
        Some(schema) if schema.declares_routes() => Ok(schema),
        _ => {
            diag!(
                "weaver-admin: {}: the laid schema does not declare routes; lay one that does first",
                WORD.spelled()
            );
            Err(LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName("state-schema".into())),
            })
        }
    }
}

/// **The tables' judgment**, before any lock and again under the run lock
/// (section 8.18, steps 1 and 2): the laid schema declares `routes`; every
/// entry's key is one of the nine, `queries` or a part of one, and that table
/// declared; every one of them the schema declares stands; and the rows pass
/// `install-state`'s rules for a table's rows and parts, its `origin` rule
/// and the checks of `state-management-spec-15` sections 1, 2, 3, 4 and 7.
/// An entry out of these refuses `TablesRefused` naming `entries`, and
/// `table` where the entry is one of the nine's or `queries`.
pub(crate) fn judge(
    agent: &AgentName,
    judged: &inventory::Inventory,
    entries: Option<&StateEntries>,
) -> Result<(), LifecycleRefusal> {
    judge_with(judged, entries, || crate::agent_principal(agent))
}

/// [`judge`], the agent's principal read by `principal`.
fn judge_with(
    judged: &inventory::Inventory,
    entries: Option<&StateEntries>,
    principal: impl FnOnce() -> Result<crate::prompt_seed::AgentPrincipal, LifecycleRefusal>,
) -> Result<(), LifecycleRefusal> {
    let verb = WORD.spelled();
    let schema = declared(judged)?;
    let Some(entries) = entries else {
        return Err(refused(TablesInput::Entries, None));
    };
    let is_declared = |name: &str| schema.table.iter().any(|table| table.name == name);
    for entry in &entries.entries {
        let Some(table) = table_of(&entry.key) else {
            diag!(
                "weaver-admin: {verb}: the entry {} names none of the nine tables nor queries",
                weaver_types::write_grammar::quoted(&entry.key)
            );
            return Err(refused(TablesInput::Entries, None));
        };
        if !is_declared(table) {
            diag!(
                "weaver-admin: {verb}: the entry {} names {table}, which the laid schema does not declare",
                weaver_types::write_grammar::quoted(&entry.key)
            );
            return Err(refused(TablesInput::Entries, Some(table)));
        }
    }
    for fixed in FIXED_TABLES {
        if is_declared(fixed.name) && !entries.entries.iter().any(|e| e.key == fixed.name) {
            diag!(
                "weaver-admin: {verb}: the laid schema declares {}, and no entry carries its rows; an empty array is a table with no row",
                fixed.name
            );
            return Err(refused(TablesInput::Entries, Some(fixed.name)));
        }
    }
    crate::prompt_seed::table_entries(judged, Some(entries), WORD, principal)
    .map_err(|fault| match fault {
        EntriesFault::Entry { key, why } => {
            diag!(
                "weaver-admin: {verb}: the entry {} is not the rows of the table it names: {why}",
                weaver_types::write_grammar::quoted(&key)
            );
            refused(TablesInput::Entries, table_of(&key))
        }
        EntriesFault::Refused(refusal) => refusal,
    })
}

/// **The answer once the leave concluded**: the run's save point stands in
/// the manifest under the name the member gave it, holding these entries, and
/// the prompt its source held where the source's line names it (section
/// 8.18, step 6). A `Left` with no save point, or one whose entries are not
/// these, or whose prompt is not the source's, is no install. `source` is the
/// restored line's `prompt`; `owner` is the manifest's, root's in production.
pub(crate) fn answer_of(
    config: &ServiceConfig,
    owner: save_points::Owner,
    frame: &loop_folder::Frame,
    entries: &StateEntries,
    source: Option<&save_points::LinePrompt>,
    report: Option<weaver_types::SavePointReport>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let verb = WORD.spelled();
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
    let reported = save_points::LinePrompt::reported(&report.prompt);
    // **The prompt is the source's** where the source's line names one: a
    // `null` or a digest. A recovered source names none, and the run's line
    // then holds what the harness read of the restored state.
    let kept = match source {
        Some(known @ (save_points::LinePrompt::Digest(_) | save_points::LinePrompt::Null)) => {
            *known == reported
        }
        _ => true,
    };
    let named = Some(entries.named.clone());
    if report.entries != named || !kept {
        diag!(
            "weaver-admin: {verb}: the Seeding run's save point {} reports the entries {:?} and the prompt {:?}, not {:?} and the restored {:?}; it is published and is now the latest, so the next load holds what it holds",
            report.name,
            report.entries,
            report.prompt,
            named,
            source
        );
        crate::record(
            config,
            verb,
            &format!(
                "refused: the save point {} does not hold the installed tables or the restored prompt, and is published as the latest",
                report.name
            ),
        );
        return Err(LifecycleRefusal::Malformed);
    }
    let lines = save_points::read_manifest(config.save_points_fd()?, owner)?;
    if !lines
        .iter()
        .any(|line| line.name == report.name && line.entries == named && line.prompt == reported)
    {
        diag!(
            "weaver-admin: {verb}: the save point {} is not on the manifest holding the tables",
            report.name
        );
        crate::record(
            config,
            verb,
            &format!("refused: the save point {} is not published", report.name),
        );
        return Err(not_published);
    }
    Ok(LifecycleAnswer::TablesInstalled {
        sha256: frame.sha256.clone(),
        bytes: frame.bytes.len() as u64,
        save_point: report.name,
    })
}

#[cfg(test)]
mod tests;
