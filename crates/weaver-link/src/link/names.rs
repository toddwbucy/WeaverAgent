//! **The names both ends of the link check** (Spec 8): a box, an agent's
//! name and an agent's identity, by the register's own rules, and bytes
//! written as hex. The store and the register's verbs read the same rules
//! from here.

/// **A box is well formed by migration 0010's rule**: `^[A-Za-z0-9_.-]+$`
/// and not `.` or `..`. The register's verbs and the pairing's first frame
/// (Spec 8.2) both read a box by it.
pub fn is_box(r#box: &str) -> bool {
    !r#box.is_empty()
        && r#box != "."
        && r#box != ".."
        && r#box
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
}

/// **A box and a name are well formed by the schema's rule, checked here
/// before any filesystem access.** The patterns are migration 0010's,
/// stated once beside them as the same rule: a name is `^[A-Za-z0-9_-]+$`,
/// a box is `^[A-Za-z0-9_.-]+$` and not `.` or `..`. Both name a directory
/// under the operator's output path, so anything with a separator, a
/// traversal or an absolute form must never reach a staging write.
pub fn well_formed(r#box: &str, name: &str) -> anyhow::Result<()> {
    let name_ok = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !name_ok {
        anyhow::bail!("{name:?} is not a box or a name: a name is letters, digits, _ and -");
    }
    if !is_box(r#box) {
        anyhow::bail!(
            "{box:?} is not a box or a name: a box is letters, digits, _, . and -, and not . or ..",
            box = r#box
        );
    }
    Ok(())
}

/// **The shape is checked where a string becomes an identity**, which is the
/// only place it can be checked once. A tuple struct with a public member is
/// a newtype the compiler holds and nothing else does: `PlanId(s)` takes any
/// string, and a derived `Deserialize` takes any string off a query or a
/// body, so section 2's claim that a key of the wrong kind is refused at the
/// boundary would hold for the type and not for the value. No surface
/// constructs one yet - section 4's sixth read takes it from a database
/// column a domain already governs - and the act that gives the matrix a
/// link is the act that would have found this the expensive way.
pub fn shaped(prefix: &str, s: &str) -> bool {
    let Some(hex) = s.strip_prefix(prefix) else {
        return false;
    };
    hex.len() == 16
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `spec` is an agent's identity: exactly `ag-` and sixteen
/// lowercase hex, as `AgentId` parses one.
pub fn is_agent_id(spec: &str) -> bool {
    shaped("ag-", spec)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
