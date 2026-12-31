//! conforms: web-the-documents-state-election-is-the-agents-as-read
//! conforms: web-a-state-election-names-only-the-kinds-that-cross
//!
//! **The state election** (Spec 6.1): the tee's election, `[state-election]`
//! in the agent's file, a member of `AgentConfig` in
//! `crates/weaver-types/src/config.rs`. Whether every kind crosses to the
//! store with its envelope, and for each kind named the payload key paths
//! that cross beside it, each dotted from the payload root.
//!
//! **The kind is closed** to the kinds that can cross: the trace's canonical
//! kinds (`crates/weaver-trace/src/event.rs`) less `save_point`, `admin.act`
//! and `tool.files`, which the tee never sends whatever the election
//! (`crates/weaver-trace/src/tee.rs`). The agent's parse admits any text
//! there, and an entry naming another kind elects nothing; the screen
//! refuses it instead, since nothing it could mean is lost. **The paths are
//! open**: the screen judges their spelling and their bounds, and never
//! whether the kind's payload holds them, which the agent does not judge
//! either.
//!
//! This crate links no crate of the agent (Spec 1). **The kinds are held to
//! the agent's source beside this crate**, by a test that reads it. The rest
//! is held by WeaverWeb's own test to the passages it keeps as read: each
//! member's name and place in the file, whether a present table requires it,
//! the default's spelling, and admin's refusal beside the store `none`.

use serde_json::{Map, Value, json};

use super::refusal::{Kind, Refused, join, object, refused};

/// **The WeaverAgent commit the state election was read at**, all but its
/// kinds. WeaverWeb's test holds it to the build's pin, `CORPUS_COMMIT`, so the pin does
/// not move until the election is reread at the new commit.
pub const STATE_ELECTION_READ_AT: &str = "5ec7ecf8fe9cb37a45e2d65298a02fc395aa4291";

/// **The kinds a row may name**: the canonical kinds in the enum's order,
/// less `save_point`, `admin.act` and `tool.files`, which the tee never sends. A test holds
/// them to the agent's own source beside this crate.
pub const KINDS: [&str; 43] = [
    "load",
    "unload",
    "session.closed",
    "turn.started",
    "turn.closed",
    "message.system",
    "message.user",
    "message.assistant",
    "message.tool_result",
    "tool.call.started",
    "tool.call.completed",
    "fault",
    "elision",
    "refusal",
    "flush",
    "model.request",
    "model.output",
    "model.measurement",
    "model.field",
    "classify.request",
    "classify.output",
    "recall",
    "message.restored",
    "score",
    "model.unrecovered_call",
    "loop.ask",
    "state.write",
    "model.context",
    "turn.path",
    "match",
    "state.clear",
    "state.append",
    "conversation.set",
    "state.filtered",
    "state.change",
    "state.remove",
    "reply.ended",
    "replay.fed",
    "replay.changed",
    "consult.request",
    "consult.output",
    "fork.opened",
    "fork.closed",
];

/// The most paths one kind's row admits (the Planner, 2026-11-13).
pub const MAX_PATHS: usize = 32;

/// The longest path admitted, in characters (the Planner, 2026-11-13).
pub const MAX_PATH_CHARS: usize = 256;

/// **The election, judged.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateElection {
    /// Whether every kind crosses with its envelope; when false, only the
    /// kinds named in `keys` cross at all.
    pub all_kinds: bool,
    /// Each kind named, in the order given, once.
    pub keys: Vec<ElectedKind>,
}

/// **One kind's election**: the kind as the canonical form spells it, and
/// its payload key paths, none being a meaningful election (presence itself
/// is state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElectedKind {
    pub kind: String,
    pub paths: Vec<String>,
}

impl StateElection {
    /// **The default election, as the agent spells it**: every kind with its
    /// envelope and no key paths, what admin resolves an absent table to.
    pub fn agents_default() -> StateElection {
        StateElection {
            all_kinds: true,
            keys: Vec::new(),
        }
    }

    /// Whether this is the default's spelling.
    pub fn is_default(&self) -> bool {
        *self == StateElection::agents_default()
    }

    /// **The canonical form a save stores**: both members, every kind's
    /// entry in its order with its paths, none an empty list.
    pub fn to_value(&self) -> Value {
        let keys: Vec<Value> = self
            .keys
            .iter()
            .map(|k| json!({"kind": k.kind, "paths": k.paths}))
            .collect();
        json!({"all_kinds": self.all_kinds, "keys": keys})
    }
}

pub(crate) const FIELD: &str = "state_election";

/// **The election a JSON value is, or the refusal naming its field**, judged
/// alone; the store's rule beside it is [`super::Document::parse`]'s.
/// Inside a present election every member is required, as the agent's
/// grammar requires them.
pub fn parse(value: &Value) -> Result<StateElection, Refused> {
    let top = object(value, FIELD, &["all_kinds", "keys"])?;
    let all_kinds = match top.get("all_kinds") {
        None | Some(Value::Null) => {
            return Err(refused(
                join(FIELD, "all_kinds"),
                Kind::Missing,
                "is required: a state election says whether every kind crosses",
            ));
        }
        Some(Value::Bool(b)) => *b,
        Some(_) => {
            return Err(refused(
                join(FIELD, "all_kinds"),
                Kind::Election,
                "is true or false",
            ));
        }
    };
    let entries = match top.get("keys") {
        None | Some(Value::Null) => {
            return Err(refused(
                join(FIELD, "keys"),
                Kind::Missing,
                "is required: a state election lists the kinds it names, none an empty list",
            ));
        }
        Some(Value::Array(entries)) => entries,
        Some(_) => {
            return Err(refused(join(FIELD, "keys"), Kind::Shape, "is not a list"));
        }
    };
    let mut keys: Vec<ElectedKind> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let path = format!("{FIELD}.keys[{i}]");
        let map = object(entry, &path, &["kind", "paths"])?;
        let kind = entry_kind(map, &path)?;
        if keys.iter().any(|k| k.kind == kind) {
            return Err(refused(
                join(&path, "kind"),
                Kind::Twice,
                "names a kind an earlier entry names: the agent would take the first entry for a kind and drop the rest",
            ));
        }
        let paths = entry_paths(map, &path)?;
        keys.push(ElectedKind { kind, paths });
    }
    Ok(StateElection { all_kinds, keys })
}

/// An entry's kind: present, a text, one of [`KINDS`].
fn entry_kind(map: &Map<String, Value>, path: &str) -> Result<String, Refused> {
    let field = join(path, "kind");
    match map.get("kind") {
        None | Some(Value::Null) => Err(refused(field, Kind::Missing, "is required")),
        Some(Value::String(s)) if s.is_empty() => Err(refused(field, Kind::Missing, "is required")),
        Some(Value::String(s)) if KINDS.contains(&s.as_str()) => Ok(s.clone()),
        Some(Value::String(_)) => Err(refused(
            field,
            Kind::Election,
            "is none of the kinds that can cross: the trace's canonical kinds, save_point, admin.act and tool.files aside, which no election matches",
        )),
        Some(_) => Err(refused(field, Kind::Shape, "is not a text")),
    }
}

/// An entry's paths: present, a list of at most [`MAX_PATHS`], each a text
/// free of control characters, at most [`MAX_PATH_CHARS`] long, with no
/// empty segment.
fn entry_paths(map: &Map<String, Value>, path: &str) -> Result<Vec<String>, Refused> {
    let field = join(path, "paths");
    let list = match map.get("paths") {
        None | Some(Value::Null) => {
            return Err(refused(
                field,
                Kind::Missing,
                "is required: a kind's paths, none an empty list",
            ));
        }
        Some(Value::Array(list)) => list,
        Some(_) => return Err(refused(field, Kind::Shape, "is not a list")),
    };
    if list.len() > MAX_PATHS {
        return Err(refused(
            field,
            Kind::Bound,
            format!("holds more than {MAX_PATHS} paths, the most the screen admits for one kind"),
        ));
    }
    let mut paths = Vec::new();
    for (j, p) in list.iter().enumerate() {
        let at = format!("{field}[{j}]");
        let Value::String(text) = p else {
            return Err(refused(at, Kind::Shape, "is not a text"));
        };
        if text.chars().any(char::is_control) {
            return Err(refused(at, Kind::Control, "holds a control character"));
        }
        if text.chars().count() > MAX_PATH_CHARS {
            return Err(refused(
                at,
                Kind::Bound,
                format!(
                    "is longer than {MAX_PATH_CHARS} characters, the longest path the screen admits"
                ),
            ));
        }
        if text.split('.').any(str::is_empty) {
            return Err(refused(
                at,
                Kind::Path,
                "has an empty segment: a path is the payload's member names joined by dots, from its root",
            ));
        }
        paths.push(text.clone());
    }
    Ok(paths)
}

#[cfg(test)]
mod tests;
