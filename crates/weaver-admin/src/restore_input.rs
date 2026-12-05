//! **The save point `restore` names, read on its standard input**, per
//! `weaver-admin-Spec` section 2 on the operator's answer of 2026-12-02,
//! which retired the declaration's `[restore]`: one line, exactly
//! `{"save_point":"<value>"}`, the value a published name or a 64-hex digest
//! of at most 255 bytes, read within 30 seconds. An input that is empty or out
//! of that shape refuses `RestoreUnnamed`, so the command line stays fixed and
//! the name is judged as data.

use weaver_types::LifecycleRefusal;

/// The line's fixed opening and close around the value.
const OPEN: &[u8] = b"{\"save_point\":\"";
const CLOSE: &[u8] = b"\"}";
/// The most bytes the value may hold.
pub(crate) const NAME_BOUND: usize = 255;
/// The most bytes the input may hold: the line at its longest and its newline.
const INPUT_BOUND: usize = OPEN.len() + NAME_BOUND + CLOSE.len() + 1;

/// **The named save point, or `RestoreUnnamed`**: the input read to its end
/// within its bound, at most one newline closing it, the line exactly the
/// shape above, and the value bare: not empty, not `.` or `..`, carrying no
/// `/`, no `"`, no `\` and no control character, so it is never a path and
/// never needs an escape. Whether it names a listed save point or a file in
/// `save-points/` is the manifest's judgment, after the locks. A read that
/// fails or passes its deadline refuses the same way, naming why on standard
/// error.
pub(crate) fn read(mut input: impl std::io::Read) -> Result<String, LifecycleRefusal> {
    let unnamed = |why: &str| {
        diag!("weaver-admin: restore: the standard input names no save point: {why}");
        LifecycleRefusal::RestoreUnnamed
    };
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 512];
    loop {
        match input.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > INPUT_BOUND {
                    return Err(unnamed(&format!("it passes {INPUT_BOUND} bytes")));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(unnamed(&format!("it does not read ({e})"))),
        }
    }
    let line = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
    if line.is_empty() {
        return Err(unnamed("it is empty"));
    }
    let Some(value) = line
        .strip_prefix(OPEN)
        .and_then(|rest| rest.strip_suffix(CLOSE))
    else {
        return Err(unnamed("it is not one line of {\"save_point\":\"<name>\"}"));
    };
    let Ok(name) = std::str::from_utf8(value) else {
        return Err(unnamed("the name is not UTF-8"));
    };
    let bare = !name.is_empty()
        && name.len() <= NAME_BOUND
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c == '/' || c == '"' || c == '\\' || c.is_control());
    if !bare {
        return Err(unnamed(
            "the name is empty, longer than 255 bytes, a dot name, or carries a slash, a quote, a backslash or a control character",
        ));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests;
