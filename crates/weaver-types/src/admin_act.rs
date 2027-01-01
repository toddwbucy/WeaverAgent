//! **One admin act's record, in the floor** (`weaver-types-Spec` section 4.2,
//! on the operator's word of 2026-12-11 that every admin act on an agent writes
//! a timed record to that agent's trace). Admin composes an [`AdminActRecord`]
//! when an act ends and queues it, the enter hands the queued records in a
//! sealed memfd named by [`HandedActs`](crate::HandedActs), and the harness
//! judges each with [`judge`] and authors its [`render`](AdminActRecord::render)
//! as `admin.act`'s payload (`weaver-trace-Spec` section 3). Admin judges each
//! queued line with the same [`judge`] before it hands it, so the harness is
//! never handed a record it would refuse.

use serde::{Deserialize, Serialize};

use crate::write_grammar;

/// The longest an act record's compact spelling may be, in bytes: the
/// recorder's `ADMIN_ACT_BOUND` (`weaver-trace-Spec` section 3). The trace
/// crate links no floor crate, so the number is written here and the harness,
/// which links both, pins the two equal at compile time.
pub const ADMIN_ACT_BOUND: usize = 4096;

/// The most act records one enter hands (`weaver-admin-coordinator-contract`
/// section 3).
pub const HANDED_ACTS_MAX: u64 = 256;

/// The most bytes an act records memfd may hold: [`HANDED_ACTS_MAX`] records of
/// at most [`ADMIN_ACT_BOUND`] bytes and a line feed each.
pub const HANDED_ACTS_BYTES: u64 = HANDED_ACTS_MAX * (ADMIN_ACT_BOUND as u64 + 1);

/// **Admin's verbs**, as its command line names them (`weaver-admin-Spec`
/// section 2). A record naming a verb that is neither here nor in
/// [`RETIRED_VERBS`] is refused, so a record carries only an act admin runs
/// or ran.
pub const ADMIN_VERBS: [&str; 24] = [
    "load",
    "unload",
    "validate",
    "stop",
    "show",
    "save-point",
    "restore",
    "force-unload",
    "install-loop",
    "read-loop",
    "remove-loop",
    "read-prompt",
    "list-save-points",
    "gate-request",
    "gate-adopt",
    "check-model",
    "install-state",
    "lay-schema",
    "install-tables",
    "release-turn",
    "refuse-turn",
    "set-conversation",
    "replay",
    "keep-save-points",
];

/// **The verbs admin ran once and runs no more**: `seed`, the word
/// `install-state` had. A record queued before the update that took the verb
/// out is of an act that ran, so [`judge`] still takes it.
pub const RETIRED_VERBS: [&str; 1] = ["seed"];

/// **The four reads**, which write no act record (`weaver-admin-Spec` section
/// 8): they change nothing, and the service asks them as often as Weaver Web
/// renders.
pub const READ_VERBS: [&str; 4] = ["show", "read-loop", "read-prompt", "list-save-points"];

/// One act admin ran on the agent, as admin saw it (`weaver-trace-Spec`
/// section 3 holds what each member means). Its members render in declaration
/// order, `inputs` absent where empty and each `Option` where `None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminActRecord {
    pub act: String,
    pub verb: String,
    pub command: String,
    pub uid: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<ActInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_point: Option<String>,
    pub started_wall_ms: u64,
    pub ended_wall_ms: u64,
    pub started_monotonic_ns: String,
    pub ended_monotonic_ns: String,
    pub boot: String,
}

/// One input of an act, by digest and length, never by value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActInput {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Why a line is not an act record. Each case names the first rule it broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActBreak {
    /// Not one JSON object under the strict reading, a member named twice or a
    /// lone surrogate among them.
    NotStrict,
    /// Not of the record's shape: a member missing, of another type, or one
    /// the type does not name.
    Shape,
    /// `act` is not 16 lowercase hexadecimal characters.
    Act,
    /// `verb` is neither one of [`ADMIN_VERBS`] nor of [`RETIRED_VERBS`].
    Verb,
    /// Not exactly one of `answer` and `refused` present.
    Outcome,
    /// A monotonic reading is not the decimal spelling of a `u64`.
    Monotonic,
    /// The monotonic end is before its start. The wall clock may step, so its
    /// two are never compared.
    Order,
    /// `boot` is not the kernel's 36-character boot identifier.
    Boot,
    /// An input's `sha256` is not 64 lowercase hexadecimal characters.
    Input,
    /// The compact spelling passes [`ADMIN_ACT_BOUND`].
    Bound,
}

impl AdminActRecord {
    /// **The record's own rendering**: compact JSON, members in declaration
    /// order. The harness authors this, never the bytes it was handed, so a
    /// record admin spelled another way lands in the canonical form.
    pub fn render(&self) -> String {
        serde_json::to_string(self).expect("an act record renders")
    }

    /// The act's duration on the monotonic clock, in whole milliseconds
    /// rounded down. `None` where a reading is not a `u64` or the end is
    /// before the start.
    pub fn elapsed_ms(&self) -> Option<u64> {
        let started: u64 = self.started_monotonic_ns.parse().ok()?;
        let ended: u64 = self.ended_monotonic_ns.parse().ok()?;
        ended.checked_sub(started).map(|ns| ns / 1_000_000)
    }
}

/// **The judgment of one line**, admin's before it hands a queued line and the
/// harness's on every record it is handed (`weaver-types-Spec` section 4.2).
pub fn judge(line: &[u8]) -> Result<AdminActRecord, ActBreak> {
    match write_grammar::parse_strict(line) {
        Ok(write_grammar::Strict::Object(_)) => {}
        _ => return Err(ActBreak::NotStrict),
    }
    let record: AdminActRecord = serde_json::from_slice(line).map_err(|_| ActBreak::Shape)?;
    if !is_lower_hex(&record.act, 16) {
        return Err(ActBreak::Act);
    }
    let verb = record.verb.as_str();
    if !ADMIN_VERBS.contains(&verb) && !RETIRED_VERBS.contains(&verb) {
        return Err(ActBreak::Verb);
    }
    if record.answer.is_some() == record.refused.is_some() {
        return Err(ActBreak::Outcome);
    }
    let started = decimal_u64(&record.started_monotonic_ns).ok_or(ActBreak::Monotonic)?;
    let ended = decimal_u64(&record.ended_monotonic_ns).ok_or(ActBreak::Monotonic)?;
    if ended < started {
        return Err(ActBreak::Order);
    }
    if !is_boot_id(&record.boot) {
        return Err(ActBreak::Boot);
    }
    if record
        .inputs
        .iter()
        .any(|input| !is_lower_hex(&input.sha256, 64))
    {
        return Err(ActBreak::Input);
    }
    if record.render().len() > ADMIN_ACT_BOUND {
        return Err(ActBreak::Bound);
    }
    Ok(record)
}

fn is_lower_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The decimal spelling of a `u64`, with no sign, no leading zero but a lone
/// `0`, and nothing a `u64` cannot hold.
fn decimal_u64(text: &str) -> Option<u64> {
    let value: u64 = text.parse().ok()?;
    (value.to_string() == text).then_some(value)
}

/// The kernel's boot identifier as `/proc/sys/kernel/random/boot_id` spells
/// it: 32 lowercase hexadecimal characters in groups of 8, 4, 4, 4 and 12.
fn is_boot_id(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(group, length)| is_lower_hex(group, length))
}

#[cfg(test)]
mod tests;
