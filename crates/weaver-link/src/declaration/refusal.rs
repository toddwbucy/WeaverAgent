//! **A refusal of the declaration's screens**, the kinds a test reads and
//! the field each names, with the readers that make one. The state
//! election's screen uses them, and the schema file's through it.

use serde_json::{Map, Value};

/// **Why a document was refused**, by kind, so a test reads the reason and
/// not its wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A required field is missing or empty.
    Missing,
    /// A requirement, or a part of one, names nothing.
    NamesNothing,
    /// A class gives both a family and a list.
    BothForms,
    /// The roster the framework would not load.
    Roster,
    /// A format other than GGUF.
    Format,
    /// An adapter out of its shape.
    Adapter,
    /// The agent's name outside its grammar.
    Name,
    /// A control character in a text.
    Control,
    /// A tunable value outside its kind: a count that is not a whole number,
    /// a real that is not a finite number.
    Sampler,
    /// A tunable value of its kind but outside the agent's range at the pin
    /// (Spec 6.1's table), judged at save.
    Range,
    /// A tool other than `sh`, or `sh` twice.
    Tool,
    /// A member the grammar does not hold.
    Unknown,
    /// A value of another shape than its field's.
    Shape,
    /// An election outside its values: a turn context other than
    /// `continuous` or `independent`, a boolean election that is not true
    /// or false, a state election's kind outside the kinds that cross.
    Election,
    /// A kind the state election names twice.
    Twice,
    /// A state election's path with an empty segment.
    Path,
    /// A state election past its bounds: more paths for a kind, or a longer
    /// path, than the screen admits.
    Bound,
    /// A state election beside the store `none`.
    Declined,
}

/// **A refusal, naming the field** by its path in the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub field: String,
    pub kind: Kind,
    pub why: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.field, self.why)
    }
}

pub fn refused(field: impl Into<String>, kind: Kind, why: impl Into<String>) -> Refused {
    Refused {
        field: field.into(),
        kind,
        why: why.into(),
    }
}

/// An object, its members within `allowed`, or the refusal naming the
/// first member it does not hold.
pub fn object<'a>(
    value: &'a Value,
    path: &str,
    allowed: &[&str],
) -> Result<&'a Map<String, Value>, Refused> {
    let Some(map) = value.as_object() else {
        return Err(refused(path, Kind::Shape, "is not an object"));
    };
    if let Some(member) = map.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(refused(
            join(path, member),
            Kind::Unknown,
            "is not a member of the declaration's grammar",
        ));
    }
    Ok(map)
}

pub fn join(path: &str, member: &str) -> String {
    if path.is_empty() {
        member.to_owned()
    } else {
        format!("{path}.{member}")
    }
}
