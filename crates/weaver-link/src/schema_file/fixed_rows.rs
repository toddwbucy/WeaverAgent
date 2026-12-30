//! **The server's checks of the fixed tables' rows** (Spec 6.4): the part of
//! the floor's save-time checks a row can be judged by alone, and the one
//! check across tables a person is told of before Install state.
//! WeaverAgent's `state-management-spec-15` states them, sections 1, 3 and
//! 4, as its B1b wrote them and act S15-B carries them (WeaverAgent's
//! act-branch commit `ea274ae24246c49ce5d0175c0b25a30d21edc177`), and
//! the agent runs the whole set again at the laying and at load, so these
//! are the page's early word and never the last one. What a row is judged
//! against beyond itself (another table's rows, a named action resolving,
//! the agent's own uid) is the agent's alone, but for the chained pair:
//!
//! - `routes`: `position` 0 or more; `caller_kind` `uid` or `group`;
//!   `caller` 0 to 4294967295, which every uid and gid lies within; `loop`
//!   a loop's name, `[a-z0-9-]{1,64}`, judged for its form alone until the
//!   operator contract's version 10 lays loops by name. **At most 16
//!   `group` rows** ([`GROUP_ROUTES_BOUND`]), counted across the table: a
//!   save or an import that would make a 17th is refused, and Install
//!   state refuses naming the 17th in the order it sends them.
//! - `gate_input`, `state_output` and `model_output`: `receives` one of
//!   five, `window` set where it receives `sentences` and only there, the
//!   action's checks below, a `file` receiver a `script` listing
//!   `external-read`, and `chains_to` a list, `[]` for none, each member
//!   an object of exactly `verb` and `noun_kind`, each text, non-empty
//!   only on a `named-query` or a `script`.
//! - `supervisory`: `conditions` a list of two or three objects of exactly
//!   `side`, `verb` and `noun_kind`, each text, `side` one of the three
//!   behaviour tables and no two on one side; `receives` `none` or `turn`;
//!   the action's checks.
//! - **An action** (a behaviour row's and a rule's): `side_effects`
//!   distinct members of the three, `action_kind` among the table's,
//!   `saves` only with `state-append`, the action fitting its kind.
//! - `tools`: `sha256` 64 lowercase hexadecimal digits and the SHA-256 of
//!   the row's `script`, `side_effects`, `placement` `internal` or
//!   `external`, `timeout_ms` 1 or more, an internal tool reaching nothing
//!   outside and not translating its returns.
//! - **A table some named append or prepared write names** (one of the operator's own,
//!   never a fixed one): `origin` exactly `operator`
//!   ([`judge_origin`]), written by the save and never by the install.
//! - `vocabulary`: `part` one of three, a noun kind's `forms` a list of
//!   text. `settings`: one of the six names, its value 1 or more.
//! - `queries` (VB-QUERIES, as WeaverAgent's `row_queries` judges a row):
//!   `name` an identifier; `words` a list of text; `statement` `SELECT`;
//!   `parameters` a list of objects of exactly `name` and `type`, no name
//!   twice; `most_rows` 1 or more; `sql` by the schema's rule for a query's
//!   text; `frame`, where it holds one, a prompt's characters, 1 to 1024
//!   bytes as JSON escapes it. **At most 64 rows, none under the name of a
//!   query the schema declares**, both told at Install state
//!   ([`query_misplaced`]). Whether a text proves is the agent's to say.
//! - **An approval** (`routes`, `supervisory`, `tools` and `queries`): `approved_by`
//!   1 to 255 printable ASCII bytes and `approved_at`
//!   `YYYY-MM-DDTHH:MM:SSZ`, a real time in UTC spelled back as read, no
//!   leap second. **Approval is given by the
//!   Approve press alone**, by a person holding `operator` on the agent,
//!   which writes the row's next version with the source `approve`, the
//!   person's `pe-` identity and the time of the write. A typed or imported
//!   value in either column is refused, so an edit is never an approval and
//!   a file never carries one in. A row of these tables is saved without
//!   its approval, the two columns being the only required ones a save may
//!   leave absent, and Install state sends no row whose head is not an
//!   approval.
//!
//! **What the rules do to rows stored before them** (the repository's rule
//! for a tightened check): a row saved under the older rules loads and
//! shows as stored, and can be edited, approved or removed. A value these
//! checks refuse is said on its row, and Install state refuses while it
//! stands, naming the table and the row; a row whose approval was typed
//! before this rule reads as not approved, since nothing shows who gave it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::row::RowRefused;

/// The approval's two columns.
pub const APPROVED_BY: &str = "approved_by";
pub const APPROVED_AT: &str = "approved_at";

/// The tables whose rows carry an approval.
pub const APPROVING: [&str; 4] = ["routes", "supervisory", "tools", "queries"];

/// The three behaviour tables, whose rows chain.
pub const BEHAVIOUR: [&str; 3] = ["gate_input", "state_output", "model_output"];

/// Whether `table`'s rows carry an approval.
pub fn approves(table: &str) -> bool {
    APPROVING.contains(&table)
}

/// Whether `column` of `table` is an approval's, which a save leaves
/// absent.
pub fn is_approval_column(table: &str, column: &str) -> bool {
    approves(table) && (column == APPROVED_BY || column == APPROVED_AT)
}

/// **A loop's name**, 1 to 64 bytes of `a` to `z`, `0` to `9` and `-`.
pub fn loop_name_admitted(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// **An approval's `approved_by`**, 1 to 255 printable ASCII bytes.
pub fn approved_by_admitted(by: &str) -> bool {
    (1..=255).contains(&by.len()) && by.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

/// **An approval's `approved_at`**, `YYYY-MM-DDTHH:MM:SSZ`, exactly 20
/// bytes and a real calendar time: spelled back as read, so a signed year
/// such as `+026` is refused, and no leap second, which the agent refuses.
pub fn approved_at_admitted(at: &str) -> bool {
    use chrono::Timelike;
    at.len() == 20
        && at.is_ascii()
        && chrono::NaiveDateTime::parse_from_str(at, APPROVED_AT_FORM)
            .is_ok_and(|t| t.nanosecond() == 0 && t.format(APPROVED_AT_FORM).to_string() == at)
}

/// **A tool's `sha256`**, 64 lowercase hexadecimal digits.
pub fn sha256_admitted(sha256: &str) -> bool {
    sha256.len() == 64
        && sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The SHA-256 of a tool's `script`, as the agent digests it: the
/// column's text as bytes, in lowercase hexadecimal.
pub fn script_sha256(script: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(script.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The three side effects a row may list.
pub const SIDE_EFFECTS: [&str; 3] = ["state-append", "external-read", "external-write"];

/// What a behaviour row receives.
pub const RECEIVES: [&str; 5] = ["none", "noun", "turn", "sentences", "file"];

/// A behaviour row's action kinds.
pub const BEHAVIOUR_KINDS: [&str; 5] = ["named-query", "save", "append", "script", "stop"];

/// A supervisory rule's action kinds.
pub const SUPERVISORY_KINDS: [&str; 4] = ["save", "append", "script", "stop"];

/// A vocabulary row's parts.
pub const PARTS: [&str; 3] = ["verb", "noun-kind", "name"];

/// The six settings `settings` may name.
pub const SETTING_NAMES: [&str; 6] = [
    "hop_budget",
    "turn_actions",
    "turn_bytes",
    "turn_internal_ms",
    "hold_ms",
    "hop_time_ms",
];

/// The spelling an approval's time is written in.
pub const APPROVED_AT_FORM: &str = "%Y-%m-%dT%H:%M:%SZ";

/// **The time of an approval**, spelled.
pub fn approved_at(at: chrono::DateTime<chrono::Utc>) -> String {
    at.format(APPROVED_AT_FORM).to_string()
}

fn refused(column: &str, why: impl Into<String>) -> RowRefused {
    RowRefused {
        column: Some(column.to_owned()),
        why: why.into(),
    }
}

/// **A row's values judged by its table's checks**, where the table is one
/// of the fixed tables; any other table's row passes. The row has passed its
/// columns' rules first ([`super::row::judge_object`]).
pub fn judge_values(table: &str, row: &Map<String, Value>) -> Result<(), RowRefused> {
    match table {
        "routes" => routes(row)?,
        "supervisory" => supervisory(row)?,
        "tools" => tools(row)?,
        "vocabulary" => vocabulary(row)?,
        "settings" => settings(row)?,
        "queries" => queries(row)?,
        t if BEHAVIOUR.contains(&t) => behaviour(row)?,
        _ => {}
    }
    if approves(table) {
        if let Some(by) = row.get(APPROVED_BY).and_then(Value::as_str)
            && !approved_by_admitted(by)
        {
            return Err(refused(APPROVED_BY, "holds 1 to 255 printable ASCII bytes"));
        }
        if let Some(at) = row.get(APPROVED_AT).and_then(Value::as_str)
            && !approved_at_admitted(at)
        {
            return Err(refused(
                APPROVED_AT,
                "holds a time in UTC as YYYY-MM-DDTHH:MM:SSZ",
            ));
        }
    }
    Ok(())
}

/// **A row a person saves or imports**: [`judge_values`], no value in an
/// approval's column, since approval is given by Approve alone, and, in a
/// table some named append or prepared write names (`appended`),
/// [`judge_origin`].
pub fn judge_saved(
    table: &str,
    appended: bool,
    row: &Map<String, Value>,
) -> Result<(), RowRefused> {
    for column in [APPROVED_BY, APPROVED_AT] {
        if is_approval_column(table, column) && row.get(column).is_some_and(|v| !v.is_null()) {
            return Err(refused(
                column,
                "is given by Approve on the rows pane, and is never typed or imported",
            ));
        }
    }
    if appended {
        judge_origin(row)?;
    }
    judge_values(table, row)
}

/// The column of a row's origin, in a table some named append names.
pub const ORIGIN: &str = "origin";

/// **The origin of every row Install state lays**: `operator`.
pub const OPERATOR: &str = "operator";

/// **A row of a table some named append names holds `origin` exactly
/// `operator`** (WeaverAgent's `weaver-admin-Spec` section 4 and
/// `weaver-admin-operator-contract` section 8.16 at its act-branch commit
/// `ea274ae24246c49ce5d0175c0b25a30d21edc177`, `state-management-spec-15`
/// VB-APPEND): the agent refuses one whose `origin` is empty or anything
/// else, check `origin`, and never writes the value in. Weaver Web writes
/// it at the save, on the Planner's answer of 2026-12-17, never at the
/// install, so the row an install sends is the row stored.
pub fn judge_origin(row: &Map<String, Value>) -> Result<(), RowRefused> {
    if row.get(ORIGIN).and_then(Value::as_str) == Some(OPERATOR) {
        Ok(())
    } else {
        Err(refused(
            ORIGIN,
            "holds operator: a row Install state lays is the operator's, and the agent refuses any other origin",
        ))
    }
}

/// **The most `group` routes an agent declares**, 16, the floor's
/// `GROUP_ROUTES_BOUND` (WeaverAgent #829, on the operator's ruling of
/// 2026-12-17), against which the agent counts `routes`' `group` rows in
/// the order they are sent and refuses the seventeenth, check
/// `group_routes`. `uid` rows are not counted.
pub const GROUP_ROUTES_BOUND: usize = 16;

/// The sentence of a route past [`GROUP_ROUTES_BOUND`].
pub const GROUP_ROUTES_SAID: &str =
    "is a 17th group route: an agent declares at most 16, and uid routes are not counted";

/// **Whether a `routes` row is a `group` route.**
pub fn is_group_route(row: &Map<String, Value>) -> bool {
    row.get("caller_kind").and_then(Value::as_str) == Some("group")
}

/// **The first of `rows`, in their order, past [`GROUP_ROUTES_BOUND`]
/// `group` routes**: its place among them, or none.
pub fn group_past_bound<'r>(
    rows: impl IntoIterator<Item = &'r Map<String, Value>>,
) -> Option<usize> {
    rows.into_iter()
        .enumerate()
        .filter(|(_, row)| is_group_route(row))
        .nth(GROUP_ROUTES_BOUND)
        .map(|(at, _)| at)
}

fn routes(row: &Map<String, Value>) -> Result<(), RowRefused> {
    if row
        .get("position")
        .and_then(Value::as_i64)
        .is_some_and(|p| p < 0)
    {
        return Err(refused("position", "holds 0 or more"));
    }
    if let Some(kind) = row.get("caller_kind").and_then(Value::as_str)
        && kind != "uid"
        && kind != "group"
    {
        return Err(refused("caller_kind", "holds uid or group"));
    }
    if row
        .get("caller")
        .and_then(Value::as_i64)
        .is_some_and(|c| u32::try_from(c).is_err())
    {
        return Err(refused("caller", "holds 0 to 4294967295"));
    }
    if let Some(name) = row.get("loop").and_then(Value::as_str)
        && !loop_name_admitted(name)
    {
        return Err(refused(
            "loop",
            "holds a loop's name, 1 to 64 of a to z, 0 to 9 and -",
        ));
    }
    Ok(())
}

/// A text value, or none for a column absent or `null`. A value's type is
/// its column's rule, judged before these checks.
fn text<'r>(row: &'r Map<String, Value>, column: &str) -> Option<&'r str> {
    row.get(column).and_then(Value::as_str)
}

/// A row's `side_effects`: a list of distinct members of the three, or
/// none where the column is absent.
fn side_effects(row: &Map<String, Value>) -> Result<BTreeSet<String>, RowRefused> {
    let bad = || {
        refused(
            "side_effects",
            "holds a list of distinct members of state-append, external-read and external-write",
        )
    };
    let mut effects = BTreeSet::new();
    let Some(value) = row.get("side_effects") else {
        return Ok(effects);
    };
    let Value::Array(list) = value else {
        return Err(bad());
    };
    for each in list {
        let effect = each
            .as_str()
            .filter(|e| SIDE_EFFECTS.contains(e))
            .ok_or_else(bad)?;
        if !effects.insert(effect.to_owned()) {
            return Err(bad());
        }
    }
    Ok(effects)
}

fn reaches_out(effects: &BTreeSet<String>) -> bool {
    effects.contains("external-read") || effects.contains("external-write")
}

/// **The checks a behaviour row and a rule share**: the side effects, the
/// kind among `kinds`, `saves` only with `state-append`, and the action
/// fitting its kind. Whether a named action resolves (a query, an append,
/// a tool) is the agent's, read against the schema and the `tools` rows.
/// Answers the kind, where it is held, and the side effects.
fn action<'r>(
    row: &'r Map<String, Value>,
    kinds: &[&str],
) -> Result<(Option<&'r str>, BTreeSet<String>), RowRefused> {
    let effects = side_effects(row)?;
    let Some(kind) = text(row, "action_kind") else {
        return Ok((None, effects));
    };
    if !kinds.contains(&kind) {
        return Err(refused(
            "action_kind",
            format!("holds one of {}", kinds.join(", ")),
        ));
    }
    let named = text(row, "action").is_some();
    let saves = text(row, "saves").is_some();
    let appends = effects.contains("state-append");
    if saves && !appends {
        return Err(refused(
            "saves",
            "is set only where side_effects lists state-append",
        ));
    }
    let fits = match kind {
        "save" => saves && !named,
        "stop" => !named && !saves,
        "append" => named && !saves && appends,
        _ => named,
    };
    if !fits {
        return Err(refused(
            "action",
            "fits its action_kind: save holds saves and no action, stop neither, append an \
             action, no saves and state-append among side_effects, named-query and script an \
             action",
        ));
    }
    Ok((Some(kind), effects))
}

/// **A behaviour row**: what it receives, its window, its action, a file
/// receiver and its chains.
fn behaviour(row: &Map<String, Value>) -> Result<(), RowRefused> {
    let receives = text(row, "receives");
    if receives.is_some_and(|r| !RECEIVES.contains(&r)) {
        return Err(refused(
            "receives",
            "holds none, noun, turn, sentences or file",
        ));
    }
    let window = match row.get("window") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_u64().ok_or_else(|| {
            refused(
                "window",
                "holds 0 or more, set where receives is sentences and only there",
            )
        })?),
    };
    if receives.is_some_and(|r| window.is_some() != (r == "sentences")) {
        return Err(refused(
            "window",
            "is set where receives is sentences, and only there",
        ));
    }
    let (kind, effects) = action(row, &BEHAVIOUR_KINDS)?;
    if receives == Some("file") && (kind != Some("script") || !effects.contains("external-read")) {
        return Err(refused(
            "receives",
            "is file only on a script listing external-read among side_effects",
        ));
    }
    let chains = chains_to(row)?;
    if !chains.is_empty() && kind.is_some_and(|k| k != "named-query" && k != "script") {
        return Err(refused(
            "chains_to",
            "is [] unless action_kind is named-query or script",
        ));
    }
    Ok(())
}

/// **A supervisory rule**: its conditions, what it receives and its action.
fn supervisory(row: &Map<String, Value>) -> Result<(), RowRefused> {
    conditions(row)?;
    if text(row, "receives").is_some_and(|r| r != "none" && r != "turn") {
        return Err(refused("receives", "holds none or turn"));
    }
    action(row, &SUPERVISORY_KINDS)?;
    Ok(())
}

/// **A tool**: its digest's form, side effects, placement, timeout, an
/// internal tool's reach and returns, and its digest of `script`.
fn tools(row: &Map<String, Value>) -> Result<(), RowRefused> {
    let digest = || {
        refused(
            "sha256",
            "holds the SHA-256 of script, 64 lowercase hexadecimal digits",
        )
    };
    if text(row, "sha256").is_some_and(|d| !sha256_admitted(d)) {
        return Err(digest());
    }
    let effects = side_effects(row)?;
    let placement = text(row, "placement");
    if placement.is_some_and(|p| p != "internal" && p != "external") {
        return Err(refused("placement", "holds internal or external"));
    }
    if row
        .get("timeout_ms")
        .and_then(Value::as_i64)
        .is_some_and(|t| t < 1)
    {
        return Err(refused("timeout_ms", "holds 1 or more"));
    }
    let internal = placement == Some("internal");
    if internal && reaches_out(&effects) {
        return Err(refused(
            "side_effects",
            "lists no external-read or external-write for an internal tool",
        ));
    }
    if internal && row.get("translate_returns").and_then(Value::as_bool) == Some(true) {
        return Err(refused(
            "translate_returns",
            "is false for an internal tool",
        ));
    }
    if let (Some(script), Some(sha256)) = (text(row, "script"), text(row, "sha256"))
        && script_sha256(script) != sha256
    {
        return Err(digest());
    }
    Ok(())
}

/// **A vocabulary row**: its part, and a noun kind's forms.
fn vocabulary(row: &Map<String, Value>) -> Result<(), RowRefused> {
    let part = text(row, "part");
    if part.is_some_and(|p| !PARTS.contains(&p)) {
        return Err(refused("part", "holds verb, noun-kind or name"));
    }
    if part == Some("noun-kind") {
        let Some(Value::Array(forms)) = row.get("forms") else {
            return Err(refused("forms", "holds a list of text on a noun-kind row"));
        };
        if !forms.iter().all(Value::is_string) {
            return Err(refused("forms", "holds a list of text on a noun-kind row"));
        }
    }
    Ok(())
}

/// **A setting**: one of the six names, its value 1 or more.
fn settings(row: &Map<String, Value>) -> Result<(), RowRefused> {
    if text(row, "name").is_some_and(|n| !SETTING_NAMES.contains(&n)) {
        return Err(refused(
            "name",
            format!("holds one of {}", SETTING_NAMES.join(", ")),
        ));
    }
    if row
        .get("value")
        .and_then(Value::as_i64)
        .is_some_and(|v| v < 1)
    {
        return Err(refused("value", "holds 1 or more"));
    }
    Ok(())
}

/// The most rows `queries` holds, since the `load` event names each one.
pub const QUERY_ROWS_BOUND: usize = 64;
/// The most bytes a query's `frame` holds, as JSON escapes it, the quotes
/// left out.
pub const FRAME_BOUND: usize = 1024;

/// **A query held as a row**, by the rules the agent judges it by.
fn queries(row: &Map<String, Value>) -> Result<(), RowRefused> {
    if text(row, "name").is_some_and(|n| !super::is_identifier(n)) {
        return Err(refused(
            "name",
            "is a lowercase ASCII letter, then at most 62 lowercase ASCII letters, digits or underscores",
        ));
    }
    if !matches!(row.get("words"), Some(Value::Array(words)) if words.iter().all(Value::is_string))
    {
        return Err(refused("words", "holds a list of text"));
    }
    if text(row, "statement") != Some("SELECT") {
        return Err(refused("statement", "holds SELECT"));
    }
    let mut names = BTreeSet::new();
    let parameters = row.get("parameters").and_then(Value::as_array);
    let fits = |p: &Value| {
        let Some(p) = p.as_object().filter(|p| p.len() == 2) else {
            return false;
        };
        text(p, "name").is_some_and(|n| super::is_identifier(n) && names.insert(n.to_owned()))
            && text(p, "type").is_some_and(|t| super::ParameterType::parse(t).is_some())
    };
    if !parameters.is_some_and(|all| all.iter().all(fits)) {
        return Err(refused(
            "parameters",
            "holds a list of objects of exactly name and type, no name twice, each type text, integer or boolean",
        ));
    }
    if row
        .get("most_rows")
        .and_then(Value::as_i64)
        .is_some_and(|n| n < 1)
    {
        return Err(refused("most_rows", "holds 1 or more"));
    }
    if text(row, "sql").is_some_and(|sql| !super::statement_admitted(sql)) {
        return Err(refused(
            "sql",
            format!(
                "holds 1 to {} bytes and no control character but tab, line feed and carriage return",
                super::SQL_BOUND
            ),
        ));
    }
    if let Some(frame) = text(row, "frame")
        && !crate::link::admin_service::carried_length(frame)
            .is_ok_and(|n| (1..=FRAME_BOUND).contains(&n))
    {
        return Err(refused(
            "frame",
            format!("holds 1 to {FRAME_BOUND} bytes and no hidden character"),
        ));
    }
    Ok(())
}

/// **The row of `queries` its place refuses**, the first in the order sent:
/// one whose name the schema gives a query of its own, or the 65th. Its
/// place, and the refusal; none where every one may stand.
pub fn query_misplaced<'r>(
    rows: impl IntoIterator<Item = &'r Map<String, Value>>,
    declared: &[super::Query],
) -> Option<(usize, RowRefused)> {
    rows.into_iter().enumerate().find_map(|(at, row)| {
        if at >= QUERY_ROWS_BOUND {
            let why = format!("is past the {QUERY_ROWS_BOUND} rows queries holds");
            return Some((at, refused("name", why)));
        }
        let taken = text(row, "name").is_some_and(|n| declared.iter().any(|q| q.name == n));
        taken.then(|| {
            let why = "names a query the schema declares, and one name has one meaning";
            (at, refused("name", why))
        })
    })
}

/// **A behaviour row's `chains_to`**, read as its `(verb, noun_kind)`
/// pairs, or refused naming the column.
pub fn chains_to(row: &Map<String, Value>) -> Result<Vec<(String, String)>, RowRefused> {
    let bad = || {
        refused(
            "chains_to",
            "holds a list of objects of exactly verb and noun_kind, [] for none",
        )
    };
    let Some(value) = row.get("chains_to") else {
        return Ok(Vec::new());
    };
    let Value::Array(list) = value else {
        return Err(bad());
    };
    list.iter()
        .map(|each| match each {
            Value::Object(pair) if pair.len() == 2 => {
                match (
                    pair.get("verb").and_then(Value::as_str),
                    pair.get("noun_kind").and_then(Value::as_str),
                ) {
                    (Some(verb), Some(kind)) => Ok((verb.to_owned(), kind.to_owned())),
                    _ => Err(bad()),
                }
            }
            _ => Err(bad()),
        })
        .collect()
}

fn conditions(row: &Map<String, Value>) -> Result<(), RowRefused> {
    let bad = || {
        refused(
            "conditions",
            "holds a list of two or three objects of exactly side, verb and noun_kind, \
             side one of gate_input, state_output and model_output, no two on one side",
        )
    };
    let Some(value) = row.get("conditions") else {
        return Ok(());
    };
    let Value::Array(list) = value else {
        return Err(bad());
    };
    if !(2..=3).contains(&list.len()) {
        return Err(bad());
    }
    let mut sides = BTreeSet::new();
    for each in list {
        let Value::Object(condition) = each else {
            return Err(bad());
        };
        let side = condition.get("side").and_then(Value::as_str);
        let fits = condition.len() == 3
            && side.is_some_and(|s| BEHAVIOUR.contains(&s))
            && condition.get("verb").is_some_and(Value::is_string)
            && condition.get("noun_kind").is_some_and(Value::is_string);
        if !fits || !sides.insert(side.unwrap_or_default().to_owned()) {
            return Err(bad());
        }
    }
    Ok(())
}

/// Each table's live rows, by name: each row's key as stored and its
/// object.
pub type KeyedRows = BTreeMap<String, Vec<(String, Map<String, Value>)>>;

/// **A chained pair that names no `state_output` row**: the behaviour
/// table, the row's key as stored, and the pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unchained {
    pub table: String,
    pub key: String,
    pub verb: String,
    pub noun_kind: String,
}

/// **The one check across tables before Install state**: each pair a
/// behaviour row's `chains_to` names is a `state_output` row's key.
/// `rows` holds each table's live rows as `(key, object)`; a row whose
/// `chains_to` does not read is the row check's, and passes here.
pub fn unchained(rows: &KeyedRows) -> Vec<Unchained> {
    let outputs: BTreeSet<(String, String)> = rows
        .get("state_output")
        .into_iter()
        .flatten()
        .filter_map(|(_, row)| {
            Some((
                row.get("verb")?.as_str()?.to_owned(),
                row.get("noun_kind")?.as_str()?.to_owned(),
            ))
        })
        .collect();
    let mut found = Vec::new();
    for table in BEHAVIOUR {
        for (key, row) in rows.get(table).into_iter().flatten() {
            for (verb, noun_kind) in chains_to(row).unwrap_or_default() {
                if !outputs.contains(&(verb.clone(), noun_kind.clone())) {
                    found.push(Unchained {
                        table: table.to_owned(),
                        key: key.clone(),
                        verb,
                        noun_kind,
                    });
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
