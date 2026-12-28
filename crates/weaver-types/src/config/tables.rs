//! The save-time checks on the nine tables' rows, per `state-management-spec-15`
//! sections 1 (VB-ROUTE), 2, 3, 4 and 7, and the `tools` digests: one pure
//! module, run by admin at the laying (`install-state`, `install-tables`) and by
//! the harness at load on the rows it read (section 8, VB-TABLES), so both judge
//! the rows alike and no organ links another (`weaver-types-Spec` section 2.1).
//!
//! The checks read the rows as the store holds them: one JSON object a row, the
//! table's columns its members. A table the schema does not declare holds no
//! row here, and a table neither among the nine nor `queries` is not read. The
//! first failing check refuses, naming the table, the row by its place in the table's rows,
//! and the check. The order is sections 1 and 2, then the `tools` rows of
//! section 7 and the rows of `queries` (section 8.1), which the behaviour
//! checks read, then sections 3 and 4, then `settings`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::schema::{
    AppendInput, NamedQuery, ParameterType, QUERIES_BOUND, QUERIES_TABLE, QUERY_FRAME_BOUND,
    QueryParameter, SchemaFile, approved_at_admitted, approved_by_admitted, is_identifier,
    loop_name_admitted, sha256_admitted, statement_admitted,
};

/// One row, as the store holds it: its columns by name.
pub type TableRow = serde_json::Map<String, Value>;

/// **When the checks run.** At the laying a route's `loop` is judged for its
/// form alone; at load it must name a laid loop, and `routes` must hold a row
/// (VB-ROUTE, on the planning seat's acceptance of 2026-12-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion<'a> {
    Laying,
    Load { laid_loops: &'a [String] },
}

/// What the checks are handed: the laid schema, the nine tables' rows by
/// table name, the agent's own uid and the groups that uid holds, and when.
#[derive(Debug, Clone, Copy)]
pub struct TablesUnderCheck<'a> {
    pub schema: &'a SchemaFile,
    pub rows: &'a BTreeMap<String, Vec<TableRow>>,
    /// The agent's uid, which no route may name.
    pub agent_uid: u32,
    /// The groups the agent's uid holds, its primary gid included, as the gate
    /// counts a dialer's groups, none of which a route may name.
    pub agent_groups: &'a [u32],
    pub occasion: Occasion<'a>,
}

/// **A refusal names the table, the row and the check** (section 8: "naming
/// the table and the row"). `row` is the row's place in the table's rows, or
/// none for a check on the table as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablesRefused {
    pub table: &'static str,
    pub row: Option<usize>,
    pub check: TablesCheck,
}

/// **Each check the rows can fail.** A refusal carries its check to an
/// operator by [`TablesCheck::wire_name`], and a check of one column by
/// [`TablesCheck::column`] (`weaver-admin-operator-contract` section 8.16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablesCheck {
    /// A column's value is missing or outside its spellings.
    Spelling { column: &'static str },
    /// Two rows hold one key.
    DuplicateKey,
    /// `approved_by` or `approved_at` is not in its one form (section 4).
    Approval { column: &'static str },
    /// A route names the agent's own uid, or a group the agent's uid holds.
    RouteOwnPrincipal,
    /// At load, a route's `loop` names no laid loop.
    RouteLoopNotLaid,
    /// At load, `routes` holds no row, so the gate would admit no one.
    RoutesEmpty,
    /// `routes` holds more than [`crate::GROUP_ROUTES_BOUND`] `group` rows,
    /// named at the first past it.
    GroupRoutes,
    /// The `verb` and `name` rows name more than one scheme digest.
    SchemeDigests,
    /// A noun maps to more than one kind.
    NounKinds,
    /// A `name` row's `kind` names no `noun-kind` row.
    NameKind,
    /// A behaviour row's `verb` or `noun_kind` is no `vocabulary` word of its
    /// part.
    PairWord { column: &'static str },
    /// A row whose `saves` is set does not list `state-append`.
    SavesWithoutStateAppend,
    /// A row's `action` and `saves` do not fit its `action_kind`, or an
    /// `append` row does not list `state-append`.
    ActionFits,
    /// A row's `action` names no query, append or `tools` row of its kind.
    ActionResolves,
    /// A `script` row lists less than its `tools` row lists.
    ScriptSideEffects,
    /// A `script` row naming an internal tool lists an external side effect.
    InternalReach,
    /// A row receiving a `file` is not a `script` row listing `external-read`.
    FileReceiver,
    /// A `save` row's key is a declared table's name.
    SaveKeyIsTable,
    /// A row of another kind chains, or a chained pair names no
    /// `state_output` row.
    ChainsTo,
    /// The `chains_to` graph has a cycle through this `state_output` row.
    Cycle,
    /// A rule has fewer than two or more than three conditions, or two on one
    /// side.
    Conditions,
    /// A condition names no row of its side's table.
    ConditionNamesNoRow,
    /// A rule's named append binds the noun, or received text where the rule
    /// receives other than the turn.
    SupervisoryAppend,
    /// A `gate_input` row with side effects is named by no rule.
    GateInputUnsupervised,
    /// A `tools` row placed `internal` lists an external side effect.
    ToolReach,
    /// A `tools` row placed `internal` translates its returns.
    ToolTranslatesInternal,
    /// A `tools` row's script does not digest to its `sha256`.
    ToolDigest,
    /// A `settings` row names no setting.
    SettingName,
    /// A `settings` row's value is not a positive integer.
    SettingValue,
    /// A `queries` row takes the name of a query the schema declares.
    QueryNameTaken,
    /// `queries` holds more than [`QUERIES_BOUND`] rows, named at the first
    /// past it.
    QueriesBound,
    /// A row Install state lays into a table some named append names carries
    /// an `origin` absent, empty or other than `operator`
    /// (`state-management-spec-15` VB-APPEND, the planning seat's answer of
    /// 2026-12-17). Judged by admin's reading of the rows, which never
    /// rewrites them, beside these checks of the nine.
    Origin,
}

impl TablesCheck {
    /// **The check's name on the wire**: the variant's name in snake case,
    /// as `TablesRefused`'s `check` carries it
    /// (`weaver-admin-operator-contract` section 8.16). One match, so a new
    /// check cannot reach an operator unnamed.
    pub fn wire_name(self) -> &'static str {
        match self {
            TablesCheck::Spelling { .. } => "spelling",
            TablesCheck::DuplicateKey => "duplicate_key",
            TablesCheck::Approval { .. } => "approval",
            TablesCheck::RouteOwnPrincipal => "route_own_principal",
            TablesCheck::RouteLoopNotLaid => "route_loop_not_laid",
            TablesCheck::RoutesEmpty => "routes_empty",
            TablesCheck::GroupRoutes => "group_routes",
            TablesCheck::SchemeDigests => "scheme_digests",
            TablesCheck::NounKinds => "noun_kinds",
            TablesCheck::NameKind => "name_kind",
            TablesCheck::PairWord { .. } => "pair_word",
            TablesCheck::SavesWithoutStateAppend => "saves_without_state_append",
            TablesCheck::ActionFits => "action_fits",
            TablesCheck::ActionResolves => "action_resolves",
            TablesCheck::ScriptSideEffects => "script_side_effects",
            TablesCheck::InternalReach => "internal_reach",
            TablesCheck::FileReceiver => "file_receiver",
            TablesCheck::SaveKeyIsTable => "save_key_is_table",
            TablesCheck::ChainsTo => "chains_to",
            TablesCheck::Cycle => "cycle",
            TablesCheck::Conditions => "conditions",
            TablesCheck::ConditionNamesNoRow => "condition_names_no_row",
            TablesCheck::SupervisoryAppend => "supervisory_append",
            TablesCheck::GateInputUnsupervised => "gate_input_unsupervised",
            TablesCheck::ToolReach => "tool_reach",
            TablesCheck::ToolTranslatesInternal => "tool_translates_internal",
            TablesCheck::ToolDigest => "tool_digest",
            TablesCheck::SettingName => "setting_name",
            TablesCheck::SettingValue => "setting_value",
            TablesCheck::QueryNameTaken => "query_name_taken",
            TablesCheck::QueriesBound => "queries_bound",
            TablesCheck::Origin => "origin",
        }
    }

    /// **The one column a check judges**, where it judges one: the column a
    /// spelling, an approval or a pair's word names, and `origin` for the
    /// origin check. `None` for a check of a row or a table.
    pub fn column(self) -> Option<&'static str> {
        match self {
            TablesCheck::Spelling { column }
            | TablesCheck::Approval { column }
            | TablesCheck::PairWord { column } => Some(column),
            TablesCheck::Origin => Some("origin"),
            _ => None,
        }
    }
}

/// The three behaviour tables, in the Spec's order.
pub const BEHAVIOUR_SIDES: [&str; 3] = ["gate_input", "state_output", "model_output"];

/// The six settings `settings` may name (VB-SETTINGS).
pub const SETTING_NAMES: [&str; 6] = [
    "hop_budget",
    "turn_actions",
    "turn_bytes",
    "turn_internal_ms",
    "hold_ms",
    "hop_time_ms",
];

const SIDE_EFFECTS: [&str; 3] = ["state-append", "external-read", "external-write"];

/// Whether a list of side effects reaches outside the agent.
fn reaches_out(effects: &BTreeSet<String>) -> bool {
    effects.contains("external-read") || effects.contains("external-write")
}

/// **Run every check of sections 1 (VB-ROUTE), 2, 3, 4 and 7 on the rows, and
/// digest every `tools` row.** `digest` is the caller's SHA-256 of a script's
/// bytes as lowercase hexadecimal, so the floor's dependency set stays its own
/// (`weaver-types-Spec` section 1); admin and the harness each hand theirs.
pub fn check_tables(
    under: &TablesUnderCheck<'_>,
    digest: &dyn Fn(&[u8]) -> String,
) -> Result<(), TablesRefused> {
    let rows = |table: &str| under.rows.get(table).map(Vec::as_slice).unwrap_or(&[]);
    routes(under, rows("routes"))?;
    let vocabulary = vocabulary(rows("vocabulary"))?;
    let tools = tools(rows("tools"), digest)?;
    let queries: HashSet<String> = row_queries(under.schema, rows(QUERIES_TABLE))?
        .into_iter()
        .map(|row| row.query.name)
        .collect();
    let mut sides: HashMap<&'static str, HashSet<(String, String)>> = HashMap::new();
    for side in BEHAVIOUR_SIDES {
        sides.insert(side, pairs(side, rows(side))?);
    }
    for side in BEHAVIOUR_SIDES {
        for (index, row) in rows(side).iter().enumerate() {
            behaviour(
                &Context {
                    schema: under.schema,
                    queries: &queries,
                    vocabulary: &vocabulary,
                    tools: &tools,
                    state_output: &sides["state_output"],
                },
                side,
                index,
                row,
            )?;
        }
    }
    cycles(rows("state_output"))?;
    supervisory(under.schema, &tools, &sides, rows("supervisory"))?;
    gate_input_supervised(rows("gate_input"), rows("supervisory"))?;
    settings(rows("settings"))?;
    Ok(())
}

fn refused(table: &'static str, row: usize, check: TablesCheck) -> TablesRefused {
    TablesRefused {
        table,
        row: Some(row),
        check,
    }
}

fn spelling(table: &'static str, row: usize, column: &'static str) -> TablesRefused {
    refused(table, row, TablesCheck::Spelling { column })
}

/// A text column's value, or none for a column absent or `null`.
fn text<'r>(row: &'r TableRow, column: &str) -> Option<&'r str> {
    row.get(column).and_then(Value::as_str)
}

/// A text column the row must hold.
fn required_text<'r>(
    table: &'static str,
    index: usize,
    row: &'r TableRow,
    column: &'static str,
) -> Result<&'r str, TablesRefused> {
    text(row, column).ok_or_else(|| spelling(table, index, column))
}

/// A column that is text where it is held, and may be absent or `null`.
fn optional_text<'r>(
    table: &'static str,
    index: usize,
    row: &'r TableRow,
    column: &'static str,
) -> Result<Option<&'r str>, TablesRefused> {
    match row.get(column) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value)),
        Some(_) => Err(spelling(table, index, column)),
    }
}

/// `side_effects`: set on every row, a list of distinct members of the three.
fn side_effects(
    table: &'static str,
    index: usize,
    row: &TableRow,
) -> Result<BTreeSet<String>, TablesRefused> {
    let bad = || spelling(table, index, "side_effects");
    let Some(Value::Array(list)) = row.get("side_effects") else {
        return Err(bad());
    };
    let mut effects = BTreeSet::new();
    for each in list {
        let effect = each
            .as_str()
            .filter(|e| SIDE_EFFECTS.contains(e))
            .ok_or_else(bad)?;
        if !effects.insert(effect.to_string()) {
            return Err(bad());
        }
    }
    Ok(effects)
}

/// An approval in its one form, for `routes`, `supervisory` and `tools`.
fn approval(table: &'static str, index: usize, row: &TableRow) -> Result<(), TablesRefused> {
    if !text(row, "approved_by").is_some_and(approved_by_admitted) {
        return Err(refused(
            table,
            index,
            TablesCheck::Approval {
                column: "approved_by",
            },
        ));
    }
    if !text(row, "approved_at").is_some_and(approved_at_admitted) {
        return Err(refused(
            table,
            index,
            TablesCheck::Approval {
                column: "approved_at",
            },
        ));
    }
    Ok(())
}

/// **VB-ROUTE's rows.**
fn routes(under: &TablesUnderCheck<'_>, rows: &[TableRow]) -> Result<(), TablesRefused> {
    const T: &str = "routes";
    let mut positions = HashSet::new();
    let mut groups = 0usize;
    for (index, row) in rows.iter().enumerate() {
        let position = row
            .get("position")
            .and_then(Value::as_i64)
            .filter(|position| *position >= 0)
            .ok_or_else(|| spelling(T, index, "position"))?;
        if !positions.insert(position) {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
        let kind = required_text(T, index, row, "caller_kind")?;
        if kind != "uid" && kind != "group" {
            return Err(spelling(T, index, "caller_kind"));
        }
        let caller = row
            .get("caller")
            .and_then(Value::as_u64)
            .and_then(|caller| u32::try_from(caller).ok())
            .ok_or_else(|| spelling(T, index, "caller"))?;
        if kind == "group" {
            groups += 1;
            if groups > crate::GROUP_ROUTES_BOUND {
                return Err(refused(T, index, TablesCheck::GroupRoutes));
            }
        }
        let own = match kind {
            "uid" => caller == under.agent_uid,
            _ => under.agent_groups.contains(&caller),
        };
        if own {
            return Err(refused(T, index, TablesCheck::RouteOwnPrincipal));
        }
        let name = required_text(T, index, row, "loop")?;
        if !loop_name_admitted(name) {
            return Err(spelling(T, index, "loop"));
        }
        if let Occasion::Load { laid_loops } = under.occasion
            && !laid_loops.iter().any(|laid| laid == name)
        {
            return Err(refused(T, index, TablesCheck::RouteLoopNotLaid));
        }
        approval(T, index, row)?;
    }
    if rows.is_empty() && matches!(under.occasion, Occasion::Load { .. }) {
        return Err(TablesRefused {
            table: T,
            row: None,
            check: TablesCheck::RoutesEmpty,
        });
    }
    Ok(())
}

/// The laid vocabulary, as the later checks read it: each part's words.
struct Vocabulary {
    verbs: HashSet<String>,
    noun_kinds: HashSet<String>,
}

/// **VB-VOCAB.** One scheme digest; each noun maps to exactly one kind; a
/// `name` row's `kind` names a `noun-kind` row.
fn vocabulary(rows: &[TableRow]) -> Result<Vocabulary, TablesRefused> {
    const T: &str = "vocabulary";
    let mut keys = HashSet::new();
    let mut verbs = HashSet::new();
    let mut noun_kinds = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let word = required_text(T, index, row, "word")?;
        let part = required_text(T, index, row, "part")?;
        if !keys.insert((word, part)) {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
        match part {
            "verb" => {
                verbs.insert(word.to_string());
            }
            "noun-kind" => {
                noun_kinds.insert(word.to_string());
            }
            "name" => {}
            _ => return Err(spelling(T, index, "part")),
        }
    }
    let mut scheme: Option<&str> = None;
    let mut kind_of: HashMap<&str, &str> = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        let word = required_text(T, index, row, "word")?;
        let part = required_text(T, index, row, "part")?;
        if (part == "verb" || part == "name")
            && let Some(digest) = optional_text(T, index, row, "scheme")?
        {
            match scheme {
                Some(first) if first != digest => {
                    return Err(refused(T, index, TablesCheck::SchemeDigests));
                }
                _ => scheme = Some(digest),
            }
        }
        match part {
            "noun-kind" => {
                let Some(Value::Array(forms)) = row.get("forms") else {
                    return Err(spelling(T, index, "forms"));
                };
                for form in forms {
                    let noun = form.as_str().ok_or_else(|| spelling(T, index, "forms"))?;
                    if kind_of
                        .insert(noun, word)
                        .is_some_and(|other| other != word)
                    {
                        return Err(refused(T, index, TablesCheck::NounKinds));
                    }
                }
            }
            "name" => {
                let kind = optional_text(T, index, row, "kind")?
                    .filter(|kind| noun_kinds.contains(*kind))
                    .ok_or_else(|| refused(T, index, TablesCheck::NameKind))?;
                if kind_of
                    .insert(word, kind)
                    .is_some_and(|other| other != kind)
                {
                    return Err(refused(T, index, TablesCheck::NounKinds));
                }
            }
            _ => {}
        }
    }
    Ok(Vocabulary { verbs, noun_kinds })
}

/// A behaviour table's keys, `verb` and `noun_kind`, refusing a second.
fn pairs(
    side: &'static str,
    rows: &[TableRow],
) -> Result<HashSet<(String, String)>, TablesRefused> {
    let mut keys = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let verb = required_text(side, index, row, "verb")?;
        let noun_kind = required_text(side, index, row, "noun_kind")?;
        if !keys.insert((verb.to_string(), noun_kind.to_string())) {
            return Err(refused(side, index, TablesCheck::DuplicateKey));
        }
    }
    Ok(keys)
}

/// A laid tool, as the behaviour checks read it.
struct Tool {
    side_effects: BTreeSet<String>,
    internal: bool,
}

/// **VB-TOOLS' rows**: placement, reach, the switch, the approval and the
/// digest.
fn tools(
    rows: &[TableRow],
    digest: &dyn Fn(&[u8]) -> String,
) -> Result<HashMap<String, Tool>, TablesRefused> {
    const T: &str = "tools";
    let mut laid = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        let name = required_text(T, index, row, "name")?;
        let script = required_text(T, index, row, "script")?;
        let sha256 = required_text(T, index, row, "sha256")?;
        if !sha256_admitted(sha256) {
            return Err(spelling(T, index, "sha256"));
        }
        let effects = side_effects(T, index, row)?;
        let internal = match required_text(T, index, row, "placement")? {
            "internal" => true,
            "external" => false,
            _ => return Err(spelling(T, index, "placement")),
        };
        let translates = row
            .get("translate_returns")
            .and_then(Value::as_bool)
            .ok_or_else(|| spelling(T, index, "translate_returns"))?;
        if row
            .get("timeout_ms")
            .and_then(Value::as_i64)
            .is_none_or(|timeout| timeout < 1)
        {
            return Err(spelling(T, index, "timeout_ms"));
        }
        if internal && reaches_out(&effects) {
            return Err(refused(T, index, TablesCheck::ToolReach));
        }
        if internal && translates {
            return Err(refused(T, index, TablesCheck::ToolTranslatesInternal));
        }
        approval(T, index, row)?;
        if digest(script.as_bytes()) != sha256 {
            return Err(refused(T, index, TablesCheck::ToolDigest));
        }
        let tool = Tool {
            side_effects: effects,
            internal,
        };
        if laid.insert(name.to_string(), tool).is_some() {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
    }
    Ok(laid)
}

/// What a row's action checks read beside the row.
struct Context<'a> {
    schema: &'a SchemaFile,
    /// The names of the queries held as rows of `queries`.
    queries: &'a HashSet<String>,
    vocabulary: &'a Vocabulary,
    tools: &'a HashMap<String, Tool>,
    state_output: &'a HashSet<(String, String)>,
}

/// The checks a behaviour row and a supervisory rule share (section 3, and
/// section 4's "the `side_effects` and `saves` checks of section 3 hold for
/// it"): the action fits its kind, resolves, and the side effects cover it.
/// Answers the row's side effects.
fn action(
    table: &'static str,
    index: usize,
    row: &TableRow,
    schema: &SchemaFile,
    queries: &HashSet<String>,
    tools: &HashMap<String, Tool>,
    kinds: &[&str],
) -> Result<(String, BTreeSet<String>), TablesRefused> {
    let effects = side_effects(table, index, row)?;
    let kind = required_text(table, index, row, "action_kind")?;
    if !kinds.contains(&kind) {
        return Err(spelling(table, index, "action_kind"));
    }
    let named = optional_text(table, index, row, "action")?;
    let saves = optional_text(table, index, row, "saves")?;
    if saves.is_some() && !effects.contains("state-append") {
        return Err(refused(table, index, TablesCheck::SavesWithoutStateAppend));
    }
    let fits = TablesCheck::ActionFits;
    let resolves = TablesCheck::ActionResolves;
    match kind {
        "save" => {
            let Some(key) = saves.filter(|_| named.is_none()) else {
                return Err(refused(table, index, fits));
            };
            if schema.table.iter().any(|declared| declared.name == key) {
                return Err(refused(table, index, TablesCheck::SaveKeyIsTable));
            }
        }
        "stop" => {
            if named.is_some() || saves.is_some() {
                return Err(refused(table, index, fits));
            }
        }
        "append" => {
            let Some(name) = named.filter(|_| saves.is_none() && effects.contains("state-append"))
            else {
                return Err(refused(table, index, fits));
            };
            if !schema.append.iter().any(|append| append.name == name) {
                return Err(refused(table, index, resolves));
            }
        }
        "named-query" => {
            let name = named.ok_or_else(|| refused(table, index, fits))?;
            // **Either place holds a query's name**: the laid schema or a row
            // of `queries` (VB-QUERIES).
            if !schema.query.iter().any(|query| query.name == name) && !queries.contains(name) {
                return Err(refused(table, index, resolves));
            }
        }
        _ => {
            // `script`
            let name = named.ok_or_else(|| refused(table, index, fits))?;
            let tool = tools
                .get(name)
                .ok_or_else(|| refused(table, index, resolves))?;
            if !tool.side_effects.is_subset(&effects) {
                return Err(refused(table, index, TablesCheck::ScriptSideEffects));
            }
            if tool.internal && reaches_out(&effects) {
                return Err(refused(table, index, TablesCheck::InternalReach));
            }
        }
    }
    Ok((kind.to_string(), effects))
}

/// A `chains_to` list: objects of exactly `verb` and `noun_kind`.
fn chained(
    table: &'static str,
    index: usize,
    row: &TableRow,
) -> Result<Vec<(String, String)>, TablesRefused> {
    let bad = || spelling(table, index, "chains_to");
    let Some(Value::Array(list)) = row.get("chains_to") else {
        return Err(bad());
    };
    list.iter()
        .map(|each| {
            let Value::Object(pair) = each else {
                return Err(bad());
            };
            match (pair.len(), text(pair, "verb"), text(pair, "noun_kind")) {
                (2, Some(verb), Some(noun_kind)) => Ok((verb.to_string(), noun_kind.to_string())),
                _ => Err(bad()),
            }
        })
        .collect()
}

/// **VB-BEHAVIOUR's save-time checks on one row.**
fn behaviour(
    context: &Context<'_>,
    side: &'static str,
    index: usize,
    row: &TableRow,
) -> Result<(), TablesRefused> {
    let verb = required_text(side, index, row, "verb")?;
    if !context.vocabulary.verbs.contains(verb) {
        return Err(refused(
            side,
            index,
            TablesCheck::PairWord { column: "verb" },
        ));
    }
    let noun_kind = required_text(side, index, row, "noun_kind")?;
    if !context.vocabulary.noun_kinds.contains(noun_kind) {
        return Err(refused(
            side,
            index,
            TablesCheck::PairWord {
                column: "noun_kind",
            },
        ));
    }
    let receives = required_text(side, index, row, "receives")?;
    if !["none", "noun", "turn", "sentences", "file"].contains(&receives) {
        return Err(spelling(side, index, "receives"));
    }
    let window = match row.get("window") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .ok_or_else(|| spelling(side, index, "window"))?,
        ),
    };
    if window.is_some() != (receives == "sentences") {
        return Err(spelling(side, index, "window"));
    }
    let (kind, effects) = action(
        side,
        index,
        row,
        context.schema,
        context.queries,
        context.tools,
        &["named-query", "save", "append", "script", "stop"],
    )?;
    if receives == "file" && (kind != "script" || !effects.contains("external-read")) {
        return Err(refused(side, index, TablesCheck::FileReceiver));
    }
    let chains = chained(side, index, row)?;
    if !chains.is_empty() && kind != "named-query" && kind != "script" {
        return Err(refused(side, index, TablesCheck::ChainsTo));
    }
    if chains
        .iter()
        .any(|pair| !context.state_output.contains(pair))
    {
        return Err(refused(side, index, TablesCheck::ChainsTo));
    }
    Ok(())
}

/// **The cycle check**: the graph whose edges run from each row to the
/// `state_output` rows its `chains_to` names has no cycle. Only a
/// `state_output` row is an edge's end, so a cycle runs through those rows
/// alone; it names the first row found on one.
fn cycles(rows: &[TableRow]) -> Result<(), TablesRefused> {
    const T: &str = "state_output";
    let place: HashMap<(String, String), usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            Some((
                (
                    text(row, "verb")?.to_string(),
                    text(row, "noun_kind")?.to_string(),
                ),
                index,
            ))
        })
        .collect();
    let edges: Vec<Vec<usize>> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            Ok(chained(T, index, row)?
                .iter()
                .filter_map(|pair| place.get(pair).copied())
                .collect())
        })
        .collect::<Result<_, TablesRefused>>()?;
    // 0 unvisited, 1 on the path, 2 done.
    let mut mark = vec![0u8; rows.len()];
    for start in 0..rows.len() {
        if mark[start] != 0 {
            continue;
        }
        let mut stack = vec![(start, 0usize)];
        mark[start] = 1;
        while let Some(&mut (node, ref mut next)) = stack.last_mut() {
            if let Some(&to) = edges[node].get(*next) {
                *next += 1;
                match mark[to] {
                    0 => {
                        mark[to] = 1;
                        stack.push((to, 0));
                    }
                    1 => return Err(refused(T, to, TablesCheck::Cycle)),
                    _ => {}
                }
            } else {
                mark[node] = 2;
                stack.pop();
            }
        }
    }
    Ok(())
}

/// **One row of `queries` read as a named query**: the query, and the most
/// rows an answer of it holds, and the sentence that hands those rows to the
/// model where the row has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowQuery {
    pub query: NamedQuery,
    pub most_rows: u64,
    pub frame: Option<String>,
}

/// **The rows of `queries` read as named queries** (`state-management-spec-15`
/// VB-QUERIES), by admin at the laying and by the member before it proves
/// them, so both judge a row by one rule: at most [`QUERIES_BOUND`] rows, each
/// name an identifier no other row and no query of the schema takes, a
/// `purpose`, `words` a list of text, `statement` `SELECT`, `parameters` a list
/// of objects of exactly `name` and `type` under the schema's own rules for
/// them, `most_rows` 1 or more, `sql` within the schema's bound for a query's
/// text, `translate_returns` a boolean, `frame` absent or 1 byte to
/// [`QUERY_FRAME_BOUND`] of a prompt's characters, and the approval. **Whether the text
/// proves is the member's**, since the floor holds no engine.
pub fn row_queries(schema: &SchemaFile, rows: &[TableRow]) -> Result<Vec<RowQuery>, TablesRefused> {
    const T: &str = QUERIES_TABLE;
    let mut names = HashSet::new();
    let mut read = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        if index >= QUERIES_BOUND {
            return Err(refused(T, index, TablesCheck::QueriesBound));
        }
        let name = required_text(T, index, row, "name")?;
        if !is_identifier(name) {
            return Err(spelling(T, index, "name"));
        }
        if !names.insert(name) {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
        if schema.query.iter().any(|query| query.name == name) {
            return Err(refused(T, index, TablesCheck::QueryNameTaken));
        }
        let purpose = required_text(T, index, row, "purpose")?;
        if !matches!(row.get("words"), Some(Value::Array(words)) if words.iter().all(Value::is_string))
        {
            return Err(spelling(T, index, "words"));
        }
        if required_text(T, index, row, "statement")? != "SELECT" {
            return Err(spelling(T, index, "statement"));
        }
        let parameters = row_parameters(row).ok_or_else(|| spelling(T, index, "parameters"))?;
        let most_rows = row
            .get("most_rows")
            .and_then(Value::as_i64)
            .and_then(|most| u64::try_from(most).ok())
            .filter(|most| *most >= 1)
            .ok_or_else(|| spelling(T, index, "most_rows"))?;
        let sql = required_text(T, index, row, "sql")?;
        if !statement_admitted(sql) {
            return Err(spelling(T, index, "sql"));
        }
        let translate_returns = row
            .get("translate_returns")
            .and_then(Value::as_bool)
            .ok_or_else(|| spelling(T, index, "translate_returns"))?;
        let frame = optional_text(T, index, row, "frame")?;
        if frame.is_some_and(|frame| {
            !(1..=QUERY_FRAME_BOUND).contains(&crate::wire::prompt_escaped_length(frame))
                || !frame.chars().all(crate::wire::prompt_admits)
        }) {
            return Err(spelling(T, index, "frame"));
        }
        approval(T, index, row)?;
        read.push(RowQuery {
            query: NamedQuery {
                name: name.to_string(),
                about: Some(purpose.to_string()),
                sql: sql.to_string(),
                parameters,
                translate_returns,
            },
            most_rows,
            frame: frame.map(str::to_string),
        });
    }
    Ok(read)
}

/// A row's `parameters`: objects of exactly `name`, an identifier no other
/// takes, and `type`. `None` where one is anything else.
fn row_parameters(row: &TableRow) -> Option<Vec<QueryParameter>> {
    let mut names = HashSet::new();
    row.get("parameters")?
        .as_array()?
        .iter()
        .map(|each| {
            let each = each.as_object().filter(|each| each.len() == 2)?;
            let name = text(each, "name").filter(|name| is_identifier(name))?;
            let parameter_type = match text(each, "type")? {
                "text" => ParameterType::Text,
                "integer" => ParameterType::Integer,
                "boolean" => ParameterType::Boolean,
                _ => return None,
            };
            names.insert(name).then(|| QueryParameter {
                name: name.to_string(),
                parameter_type,
            })
        })
        .collect()
}

/// **VB-SUPERVISORY's save-time checks.**
fn supervisory(
    schema: &SchemaFile,
    tools: &HashMap<String, Tool>,
    sides: &HashMap<&'static str, HashSet<(String, String)>>,
    rows: &[TableRow],
) -> Result<(), TablesRefused> {
    const T: &str = "supervisory";
    let mut ids = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let id = required_text(T, index, row, "id")?;
        if !ids.insert(id) {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
        for (side, verb, noun_kind) in conditions(index, row)? {
            if !sides[side].contains(&(verb, noun_kind)) {
                return Err(refused(T, index, TablesCheck::ConditionNamesNoRow));
            }
        }
        let receives = required_text(T, index, row, "receives")?;
        if receives != "none" && receives != "turn" {
            return Err(spelling(T, index, "receives"));
        }
        let (kind, _) = action(
            T,
            index,
            row,
            schema,
            // A rule runs no named query, so none is handed to resolve.
            &HashSet::new(),
            tools,
            &["save", "append", "script", "stop"],
        )?;
        if kind == "append" {
            let name = text(row, "action").unwrap_or_default();
            let binds = |input: AppendInput| {
                schema
                    .append
                    .iter()
                    .filter(|append| append.name == name)
                    .flat_map(|append| &append.binding)
                    .any(|binding| binding.input == input)
            };
            if binds(AppendInput::Noun) || (binds(AppendInput::Received) && receives != "turn") {
                return Err(refused(T, index, TablesCheck::SupervisoryAppend));
            }
        }
        approval(T, index, row)?;
    }
    Ok(())
}

/// A rule's conditions: two or three `{side, verb, noun_kind}`, each on a
/// different side.
fn conditions(
    index: usize,
    row: &TableRow,
) -> Result<Vec<(&'static str, String, String)>, TablesRefused> {
    const T: &str = "supervisory";
    let bad = || spelling(T, index, "conditions");
    let Some(Value::Array(list)) = row.get("conditions") else {
        return Err(bad());
    };
    let mut seen = HashSet::new();
    let mut read = Vec::with_capacity(list.len());
    for each in list {
        let Value::Object(condition) = each else {
            return Err(bad());
        };
        let side = text(condition, "side")
            .and_then(|side| BEHAVIOUR_SIDES.iter().copied().find(|known| *known == side));
        match (
            condition.len(),
            side,
            text(condition, "verb"),
            text(condition, "noun_kind"),
        ) {
            (3, Some(side), Some(verb), Some(noun_kind)) => {
                if !seen.insert(side) {
                    return Err(refused(T, index, TablesCheck::Conditions));
                }
                read.push((side, verb.to_string(), noun_kind.to_string()));
            }
            _ => return Err(bad()),
        }
    }
    if !(2..=3).contains(&read.len()) {
        return Err(refused(T, index, TablesCheck::Conditions));
    }
    Ok(read)
}

/// **The gate-input side-effect check:** every `gate_input` row whose
/// `side_effects` is not `[]` is named in the conditions of at least one rule.
fn gate_input_supervised(
    gate_input: &[TableRow],
    supervisory: &[TableRow],
) -> Result<(), TablesRefused> {
    let named: HashSet<(String, String)> = supervisory
        .iter()
        .enumerate()
        .filter_map(|(index, row)| conditions(index, row).ok())
        .flatten()
        .filter(|(side, _, _)| *side == "gate_input")
        .map(|(_, verb, noun_kind)| (verb, noun_kind))
        .collect();
    for (index, row) in gate_input.iter().enumerate() {
        let quiet = matches!(row.get("side_effects"), Some(Value::Array(list)) if list.is_empty());
        let pair = (
            text(row, "verb").unwrap_or_default().to_string(),
            text(row, "noun_kind").unwrap_or_default().to_string(),
        );
        if !quiet && !named.contains(&pair) {
            return Err(refused(
                "gate_input",
                index,
                TablesCheck::GateInputUnsupervised,
            ));
        }
    }
    Ok(())
}

/// **VB-SETTINGS' rows**: one of the six names, a positive integer value.
fn settings(rows: &[TableRow]) -> Result<(), TablesRefused> {
    const T: &str = "settings";
    let mut names = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let name = required_text(T, index, row, "name")?;
        if !SETTING_NAMES.contains(&name) {
            return Err(refused(T, index, TablesCheck::SettingName));
        }
        if !names.insert(name) {
            return Err(refused(T, index, TablesCheck::DuplicateKey));
        }
        if row
            .get("value")
            .and_then(Value::as_i64)
            .is_none_or(|value| value <= 0)
        {
            return Err(refused(T, index, TablesCheck::SettingValue));
        }
    }
    Ok(())
}

// The tests parse a schema file, which takes the `config` feature.
#[cfg(all(test, feature = "config"))]
mod tests;
