//! **A loop's change of a declared table's row, on the harness's side**, per
//! `weaver-coordinator-loop-contract` section 2.2's row 13 and
//! `weaver-coordinator-state-contract` section 2: the state member's answers read,
//! the columns the harness fills, and the origin it computes
//! (`state-management-spec-15` VB-ORIGIN). The port itself is
//! [`crate::engine::Ports::change_state`].

use serde_json::value::RawValue;
use weaver_trace::Origin;
use weaver_types::write_grammar::{Strict, WRITTEN_BOUND, parse_strict, written};

/// **What a change came to**, the value the loop reads. `Unanswered` is no
/// answer in time, so the row may stand; a `Refused` changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateChanged {
    Landed,
    Refused(&'static str),
    Unanswered,
}

/// **A change's answer from the port**: what it came to, and the record it made,
/// which stands wherever the member prepared it. A refusal before the record
/// names none, so a reader of the record tells a refused change from a landed
/// one by its ask (`weaver-trace-Spec` section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub came_to: StateChanged,
    pub written: Option<weaver_trace::Written>,
}

impl From<StateChanged> for Changed {
    fn from(came_to: StateChanged) -> Self {
        Changed {
            came_to,
            written: None,
        }
    }
}

impl StateChanged {
    /// The value as the `return` and the `loop.ask` carry it.
    pub(crate) fn value(self) -> serde_json::Value {
        match self {
            StateChanged::Landed => serde_json::json!({"landed": true}),
            StateChanged::Refused(reason) => serde_json::json!({"refused": reason}),
            StateChanged::Unanswered => serde_json::Value::Null,
        }
    }
}

/// What a change does to its row, as the member's `prepare` answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Does {
    Add,
    Change,
    Remove,
}

/// What the harness fills in one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fill {
    Turn,
    Time,
    Origin,
}

/// **The member's `prepare` answer**: a refusal by its reason, or the change as
/// it would run, `before` the whole row that stands where it changes or removes
/// one.
#[derive(Debug, Clone)]
pub(crate) enum PrepareAnswer {
    Refused(&'static str),
    Prepared(Prepared),
}

#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    pub(crate) does: Does,
    pub(crate) table: String,
    pub(crate) fills: Vec<(String, Fill)>,
    pub(crate) before: Option<Before>,
}

/// The old row, as its spelling crossed and as its members read.
#[derive(Debug, Clone)]
pub(crate) struct Before {
    pub(crate) spelled: Box<RawValue>,
    members: Vec<(String, Strict)>,
}

/// The object `{"answer":{"<ask>":V}}` holds, V as the strict reading has it.
fn answer_of(line: &str, ask: &str) -> Option<Strict> {
    let sole = |value: Strict, name: &str| match value {
        Strict::Object(mut members) if members.len() == 1 && members[0].0 == name => {
            Some(members.remove(0).1)
        }
        _ => None,
    };
    let frame = parse_strict(line.as_bytes()).ok()?;
    sole(sole(frame, "answer")?, ask)
}

/// The reason a `{"refused":R}` names, one of `listed`, and `None` for any
/// other value.
fn refusal(value: &Strict, listed: &[&'static str]) -> Option<&'static str> {
    match value {
        Strict::Object(members) => match members.as_slice() {
            [(name, Strict::Str(reason))] if name == "refused" => {
                listed.iter().find(|each| *each == reason).copied()
            }
            _ => None,
        },
        _ => None,
    }
}

/// **Parse the `prepare` answer**, or nothing where it is not one: `does`,
/// `table` and `fills`, then `before`, which stands exactly where the change is
/// no add and holds within a written value's bound, so the record made from it
/// is never one the recorder refuses.
pub(crate) fn parse_prepare_answer(line: &str) -> Option<PrepareAnswer> {
    let value = answer_of(line, "prepare")?;
    let reasons = ["unknown-write", "values", "no-row", "row-stands"];
    if let Some(reason) = refusal(&value, &reasons) {
        return Some(PrepareAnswer::Refused(reason));
    }
    let Strict::Object(members) = value else {
        return None;
    };
    let mut members = members.into_iter();
    let mut next = |name: &str| members.next().filter(|(each, _)| each == name);
    let does = match next("does")?.1 {
        Strict::Str(does) => match does.as_str() {
            "add" => Does::Add,
            "change" => Does::Change,
            "remove" => Does::Remove,
            _ => return None,
        },
        _ => return None,
    };
    let Strict::Str(table) = next("table")?.1 else {
        return None;
    };
    let Strict::Object(filled) = next("fills")?.1 else {
        return None;
    };
    let fills = filled
        .into_iter()
        .map(|(column, input)| match input {
            Strict::Str(input) => match input.as_str() {
                "turn" => Some((column, Fill::Turn)),
                "time" => Some((column, Fill::Time)),
                "origin" => Some((column, Fill::Origin)),
                _ => None,
            },
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let before = match members.next() {
        None => None,
        Some((name, row @ Strict::Object(_))) if name == "before" => {
            let spelled = written(&row).ok()?;
            let Strict::Object(held) = row else {
                return None;
            };
            Some(Before {
                spelled: RawValue::from_string(spelled).ok()?,
                members: held,
            })
        }
        Some(_) => return None,
    };
    if members.next().is_some() || before.is_some() != (does != Does::Add) {
        return None;
    }
    Some(PrepareAnswer::Prepared(Prepared {
        does,
        table,
        fills,
        before,
    }))
}

/// **Parse the `append` answer**: true where the change landed, false where
/// the member names a refusal, and `None` where the line is no such answer.
pub(crate) fn parse_append_answer(line: &str) -> Option<bool> {
    let value = answer_of(line, "append")?;
    if value == Strict::Str("landed".into()) {
        return Some(true);
    }
    let reasons = ["landing-refused", "unknown-append", "no-record"];
    refusal(&value, &reasons).map(|_| false)
}

/// An origin's place in the order of trust, least trusted first
/// (`weaver-state-Spec` section 4).
fn rank(origin: Origin) -> u8 {
    match origin {
        Origin::External => 0,
        Origin::Tool => 1,
        Origin::Model => 2,
        Origin::Loop => 3,
        Origin::Runtime => 4,
        Origin::Operator => 5,
    }
}

/// The origin a row's own column spells, `external` for any other text.
fn origin_held(before: &Before) -> Origin {
    let held = before.members.iter().find(|(name, _)| name == "origin");
    match held {
        Some((_, Strict::Str(spelled))) => match spelled.as_str() {
            "tool" => Origin::Tool,
            "model" => Origin::Model,
            "loop" => Origin::Loop,
            "runtime" => Origin::Runtime,
            "operator" => Origin::Operator,
            _ => Origin::External,
        },
        _ => Origin::External,
    }
}

/// **An answer the pass handed the loop**, the record that carried it and its
/// mark: what a changed row's text may be a copy of.
#[derive(Debug, Clone)]
pub(crate) struct Handed {
    pub(crate) sequence: weaver_trace::Sequence,
    pub(crate) origin: Origin,
    pub(crate) value: String,
    /// What the model said, where the answer is a decode's: a value is looked
    /// for in it at any length.
    pub(crate) said: Option<String>,
}

/// The least bytes a text holds to be looked for inside another
/// (`state-management-spec-15` VB-ORIGIN): a shorter one matches by chance, so
/// it is compared whole.
const HELD_BYTES: usize = 8;

/// Whether one text is a copy of the other, or holds one, or is a piece of it.
fn copies(one: &str, other: &str) -> bool {
    let holds = |long: &str, short: &str| short.len() >= HELD_BYTES && long.contains(short);
    one == other || holds(one, other) || holds(other, one)
}

/// Every text of a value, at any depth: a string that is itself JSON, as a
/// recalled event's content is, gives its own texts beside it.
fn texts(value: &serde_json::Value, found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => {
            if text.trim_start().starts_with(['{', '[', '"'])
                && let Ok(inner) = serde_json::from_str(text)
            {
                texts(&inner, found);
            }
            found.push(text.clone());
        }
        // A number a tool returned is text the model may repeat.
        serde_json::Value::Number(number) => found.push(number.to_string()),
        serde_json::Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        serde_json::Value::Object(members) => {
            members.values().for_each(|member| texts(member, found));
        }
        _ => {}
    }
}

/// Whether `text` holds or repeats any text of the JSON `value`.
pub(crate) fn holds_of(text: &str, value: &str) -> bool {
    let mut found = vec![value.trim().to_string()];
    if let Ok(value) = serde_json::from_str(value) {
        texts(&value, &mut found);
    }
    found
        .iter()
        .any(|each| !each.is_empty() && copies(text, each))
}

/// **The mark of what a change leaves as it is**: the old row's, where the
/// write takes not every column that holds something, since the row's `origin`
/// is written anew over the text that stays. `None` where nothing stays.
fn origin_left(
    values: &[(String, Strict)],
    before: &Before,
    fills: &[(String, Fill)],
) -> Option<Origin> {
    let stays = before.members.iter().any(|(name, held)| {
        *held != Strict::Null
            && !values.iter().any(|(each, _)| each == name)
            && !fills.iter().any(|(each, _)| each == name)
    });
    stays.then(|| origin_held(before))
}

/// **The origin of a prepared change's row**: that of the values the loop
/// hands over, and in a change that of what it leaves as it is, the least
/// trusted.
pub(crate) fn origin_of_row(
    values: &[(String, Strict)],
    prepared: &Prepared,
    line: &str,
    mark: Origin,
    handed: &[Handed],
) -> Origin {
    let judged = origin_of(values, prepared.before.as_ref(), line, mark, handed);
    let left = match (&prepared.before, prepared.does) {
        (Some(before), Does::Change) => origin_left(values, before, &prepared.fills),
        _ => None,
    };
    left.into_iter()
        .chain([judged])
        .min_by_key(|origin| rank(*origin))
        .unwrap_or(judged)
}

/// **The origin of the values a loop hands over** (`state-management-spec-15`
/// VB-ORIGIN, the rules on a copy and on a mix): one that stands letter for
/// letter in the turn's line has the line's mark, and one the old row held has
/// that row's. Any other is the loop's own, or the least trusted mark of the
/// line it holds and of each answer the pass handed it whose text it copies. **What stands
/// in a decode's text is that decode's at any length**, an integer by its digits, since a
/// chance match lowers the mark and never raises it. The least trusted of the
/// values is the whole's. A `null` and an empty text hold nothing and are not judged.
fn origin_of(
    values: &[(String, Strict)],
    before: Option<&Before>,
    line: &str,
    mark: Origin,
    handed: &[Handed],
) -> Origin {
    let judged = values.iter().filter_map(|(name, value)| {
        let spelled = match value {
            Strict::Null => return None,
            Strict::Str(text) if text.is_empty() => return None,
            Strict::Str(text) => Some(text.clone()),
            Strict::Int(number) => Some(number.to_string()),
            Strict::Neg(number) => Some(number.to_string()),
            _ => None,
        };
        let stands_in = |text: &str| spelled.as_ref().is_some_and(|each| text.contains(each));
        if stands_in(line) {
            return Some(mark);
        }
        let kept = before.filter(|row| {
            row.members
                .iter()
                .any(|(each, held)| each == name && held == value)
        });
        if let Some(row) = kept {
            return Some(origin_held(row));
        }
        // The bound of eight bytes is a text's: no other value is looked for elsewhere.
        let text = match value {
            Strict::Str(text) => Some(text.as_str()),
            _ => None,
        };
        let copied = handed
            .iter()
            .filter(|each| rank(each.origin) < rank(Origin::Loop))
            .filter(|each| {
                each.said.as_deref().is_some_and(stands_in)
                    || text.is_some_and(|text| holds_of(text, &each.value))
            })
            .map(|each| each.origin);
        // A text that holds the line, and more, holds what the dialer sent.
        let holds_line = text
            .is_some_and(|text| !line.is_empty() && copies(text, line))
            .then_some(mark);
        copied
            .chain(holds_line)
            .chain([Origin::Loop])
            .min_by_key(|origin| rank(*origin))
    });
    judged
        .min_by_key(|origin| rank(*origin))
        .unwrap_or(Origin::Loop)
}

/// **The record's `values`**: the loop's own, then the columns the harness
/// fills, spelled as one object. `None` where the spelling passes a written
/// value's bound, or the loop named a column that is the harness's.
pub(crate) fn filled(
    values: &[(String, Strict)],
    fills: &[(String, Fill)],
    turn: &str,
    origin: Origin,
    now_ms: u64,
) -> Option<Box<RawValue>> {
    let mut members = values.to_vec();
    for (column, fill) in fills {
        if members.iter().any(|(name, _)| name == column) {
            return None;
        }
        let text = match fill {
            Fill::Turn => turn.to_string(),
            Fill::Time => utc(now_ms),
            Fill::Origin => serde_json::to_value(origin).ok()?.as_str()?.to_string(),
        };
        members.push((column.clone(), Strict::Str(text)));
    }
    let spelled = written(&Strict::Object(members)).ok()?;
    debug_assert!(spelled.len() <= WRITTEN_BOUND);
    RawValue::from_string(spelled).ok()
}

/// A wall time to the second in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
fn utc(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // The civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests;
