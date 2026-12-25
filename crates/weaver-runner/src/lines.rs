//! **The lines** (`weaver-runner-Spec` section 8, contract sections 2, 3 and
//! 5): the request line's parse and its judgments in order, the cancel line,
//! and the answer line, written compactly as UTF-8 with no character escaped
//! but those JSON requires.

use std::collections::HashSet;

use serde_json::Value;

use crate::vector::Vector;

/// The path grammar's bounds (contract section 2.2).
pub const PATH_MAX_BYTES: usize = 1_024;
pub const PATH_MAX_COMPONENTS: usize = 16;
pub const COMPONENT_MAX_BYTES: usize = 255;
/// `detail`'s bound: at most 1024 bytes of ASCII, the runner's own text.
pub const DETAIL_MAX_BYTES: usize = 1_024;

/// One request, judged within its bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    RunPython {
        id: String,
        code: String,
        timeout_ms: u64,
    },
    WriteFile {
        id: String,
        path: String,
        bytes: Vec<u8>,
        timeout_ms: u64,
    },
}

impl Request {
    pub fn id(&self) -> &str {
        match self {
            Request::RunPython { id, .. } | Request::WriteFile { id, .. } => id,
        }
    }
}

/// `refused`'s words (contract section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    RequestMalformed,
    RequestLate,
    RequestTooLarge,
    TimeoutRefused,
    CodeTooLarge,
    PathRefused,
    FileTooLarge,
    FolderFull,
    Busy,
    Stopping,
}

impl Refusal {
    pub fn word(self) -> &'static str {
        match self {
            Refusal::RequestMalformed => "request_malformed",
            Refusal::RequestLate => "request_late",
            Refusal::RequestTooLarge => "request_too_large",
            Refusal::TimeoutRefused => "timeout_refused",
            Refusal::CodeTooLarge => "code_too_large",
            Refusal::PathRefused => "path_refused",
            Refusal::FileTooLarge => "file_too_large",
            Refusal::FolderFull => "folder_full",
            Refusal::Busy => "busy",
            Refusal::Stopping => "stopping",
        }
    }
}

/// `errored`'s words, the runner's own (contract section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    CgroupFailed,
    LayerFailed,
    StartFailed,
    WriteFailed,
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::CgroupFailed => "cgroup_failed",
            Fault::LayerFailed => "layer_failed",
            Fault::StartFailed => "start_failed",
            Fault::WriteFailed => "write_failed",
        }
    }
}

/// Who ended a `run_python` before its own end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Clock,
    Cancel,
    Unload,
}

impl By {
    pub fn word(self) -> &'static str {
        match self {
            By::Clock => "clock",
            By::Cancel => "cancel",
            By::Unload => "unload",
        }
    }
}

/// One captured stream: its kept bytes and the count of the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capture {
    pub kept: Vec<u8>,
    pub dropped: u64,
}

impl Capture {
    /// Keep `bytes` up to `bound` in all, and count the rest as dropped.
    pub fn take(&mut self, bytes: &[u8], bound: u64) {
        let room = usize::try_from(bound)
            .unwrap_or(usize::MAX)
            .saturating_sub(self.kept.len());
        let kept = bytes.len().min(room);
        self.kept.extend_from_slice(&bytes[..kept]);
        self.dropped += (bytes.len() - kept) as u64;
    }
}

/// How a program ended on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Exit(i32),
    Signal(i32),
}

/// One answer, of one of the four kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Ran {
        id: String,
        ended: Ended,
        stdout: Capture,
        stderr: Capture,
        wall_ms: u64,
    },
    Wrote {
        id: String,
        path: String,
        bytes: u64,
        sha256: String,
    },
    Refused {
        id: Option<String>,
        word: Refusal,
        detail: String,
    },
    Errored {
        id: String,
        word: Fault,
        detail: String,
    },
    Killed {
        id: String,
        by: By,
        stdout: Capture,
        stderr: Capture,
        wall_ms: u64,
    },
}

impl Answer {
    pub fn refused(id: Option<&str>, word: Refusal, detail: impl Into<String>) -> Answer {
        Answer::Refused {
            id: id.map(str::to_owned),
            word,
            detail: detail.into(),
        }
    }

    pub fn errored(id: &str, word: Fault, detail: impl Into<String>) -> Answer {
        Answer::Errored {
            id: id.to_owned(),
            word,
            detail: detail.into(),
        }
    }

    /// **The answer line**, compact UTF-8 ending in one newline. `serde_json`
    /// escapes the quote, the backslash and the control characters and writes
    /// every other character as its own bytes (section 8), so a plain stream
    /// crosses in at most twice its kept bytes.
    pub fn line(&self) -> Vec<u8> {
        let string = |text: &str| Value::String(text.to_owned()).to_string();
        let id = |id: Option<&str>| id.map_or_else(|| "null".to_owned(), string);
        let mut out = match self {
            Answer::Ran {
                id: request,
                ended,
                stdout,
                stderr,
                wall_ms,
            } => {
                let end = match ended {
                    Ended::Exit(code) => format!("\"exit\":{code}"),
                    Ended::Signal(signal) => format!("\"signal\":{signal}"),
                };
                format!(
                    "{{\"result\":{{\"id\":{},{end},{},{},\"stdout_dropped\":{},\"stderr_dropped\":{},\"wall_ms\":{wall_ms}}}}}",
                    string(request),
                    stream("stdout", stdout),
                    stream("stderr", stderr),
                    stdout.dropped,
                    stderr.dropped,
                )
            }
            Answer::Wrote {
                id: request,
                path,
                bytes,
                sha256,
            } => format!(
                "{{\"result\":{{\"id\":{},\"path\":{},\"bytes\":{bytes},\"sha256\":{}}}}}",
                string(request),
                string(path),
                string(sha256),
            ),
            Answer::Refused {
                id: request,
                word,
                detail,
            } => format!(
                "{{\"refused\":{{\"id\":{},\"word\":{},\"detail\":{}}}}}",
                id(request.as_deref()),
                string(word.word()),
                string(&bounded_detail(detail)),
            ),
            Answer::Errored {
                id: request,
                word,
                detail,
            } => format!(
                "{{\"errored\":{{\"id\":{},\"word\":{},\"detail\":{}}}}}",
                string(request),
                string(word.word()),
                string(&bounded_detail(detail)),
            ),
            Answer::Killed {
                id: request,
                by,
                stdout,
                stderr,
                wall_ms,
            } => format!(
                "{{\"killed\":{{\"id\":{},\"by\":{},{},{},\"stdout_dropped\":{},\"stderr_dropped\":{},\"wall_ms\":{wall_ms}}}}}",
                string(request),
                string(by.word()),
                stream("stdout", stdout),
                stream("stderr", stderr),
                stdout.dropped,
                stderr.dropped,
            ),
        }
        .into_bytes();
        out.push(b'\n');
        out
    }
}

/// **A captured stream as it crosses** (contract section 3): the plain
/// member where its kept bytes are valid UTF-8 with no control character but
/// tab, line feed and carriage return, else the `_base64` member, never both.
fn stream(name: &str, capture: &Capture) -> String {
    match std::str::from_utf8(&capture.kept) {
        Ok(text)
            if text
                .chars()
                .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r')) =>
        {
            format!("\"{name}\":{}", Value::String(text.to_owned()))
        }
        _ => format!(
            "\"{name}_base64\":\"{}\"",
            crate::base64::encode(&capture.kept)
        ),
    }
}

/// `detail` held to its bound: printable ASCII and space alone, at most 1024
/// bytes. It is the runner's own text, so a byte past either is the runner's
/// fault, cut rather than carried.
fn bounded_detail(detail: &str) -> String {
    detail
        .chars()
        .map(|c| {
            if c == ' ' || c.is_ascii_graphic() {
                c
            } else {
                '?'
            }
        })
        .take(DETAIL_MAX_BYTES)
        .collect()
}

/// Is `id` 16 lowercase hexadecimal characters?
fn id_shaped(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Is `path` within the grammar of contract section 2.2?
pub fn path_in_grammar(path: &str) -> bool {
    if path.is_empty() || path.len() > PATH_MAX_BYTES {
        return false;
    }
    let components: Vec<&str> = path.split('/').collect();
    components.len() <= PATH_MAX_COMPONENTS
        && components.iter().all(|c| {
            !c.is_empty()
                && c.len() <= COMPONENT_MAX_BYTES
                && *c != "."
                && *c != ".."
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
}

/// **Parse and judge one request line** (section 8), its newline excluded,
/// in this order: the shape (`request_malformed`, with the `id` where it
/// reads), then `timeout_refused`, `code_too_large`, and for a write
/// `path_refused` and `file_too_large`. The line's bound is judged at the
/// read, before this (`request_too_large`).
pub fn parse_request(line: &[u8], vector: &Vector) -> Result<Request, Answer> {
    let malformed =
        |id: Option<&str>, detail: &str| Answer::refused(id, Refusal::RequestMalformed, detail);
    let value: Value = serde_json::from_slice(line)
        .map_err(|_| malformed(None, "the line is not one JSON value"))?;
    let duplicate = duplicate_key(line);
    // A key named twice in the outer object, or `id` named twice, leaves no
    // one `id` to read.
    if let Some((depth, key)) = &duplicate
        && (*depth == 1 || (*depth == 2 && key == "id"))
    {
        return Err(malformed(None, "the line names a key twice"));
    }
    let Value::Object(outer) = value else {
        return Err(malformed(None, "the line is not an object"));
    };
    if outer.len() != 1 {
        return Err(malformed(None, "the line names no request or two"));
    }
    let (kind, inner) = outer.into_iter().next().expect("one member");
    let members: &[&str] = match kind.as_str() {
        "run_python" => &["id", "code", "timeout_ms"],
        "write_file" => &["id", "path", "base64", "timeout_ms"],
        _ => {
            return Err(malformed(
                None,
                "the line names no request of this contract",
            ));
        }
    };
    let Value::Object(inner) = inner else {
        return Err(malformed(None, "the request is not an object"));
    };
    let id = match inner.get("id") {
        Some(Value::String(id)) if id_shaped(id) => Some(id.clone()),
        _ => None,
    };
    let refuse = |detail: &str| malformed(id.as_deref(), detail);
    if duplicate.is_some() {
        return Err(refuse("the line names a key twice"));
    }
    if inner.len() != members.len() || !members.iter().all(|m| inner.contains_key(*m)) {
        return Err(refuse(
            "the request lacks a member or carries one not named",
        ));
    }
    let Some(id) = id.clone() else {
        return Err(refuse("the id is not 16 lowercase hexadecimal characters"));
    };
    let text = |name: &str| match &inner[name] {
        Value::String(text) => Ok(text.clone()),
        _ => Err(malformed(Some(&id), &format!("{name} is not a string"))),
    };
    let code = if kind == "run_python" {
        Some(text("code")?)
    } else {
        None
    };
    let path = if kind == "write_file" {
        Some(text("path")?)
    } else {
        None
    };
    let base64 = if kind == "write_file" {
        Some(text("base64")?)
    } else {
        None
    };
    let timeout_ms = match inner["timeout_ms"].as_u64() {
        Some(ms) if (1..=vector.clock_max_ms()).contains(&ms) => ms,
        _ => {
            return Err(Answer::refused(
                Some(&id),
                Refusal::TimeoutRefused,
                format!(
                    "timeout_ms is not an integer from 1 to {}",
                    vector.clock_max_ms()
                ),
            ));
        }
    };
    if let Some(code) = code {
        if code.len() as u64 > vector.code_bytes {
            return Err(Answer::refused(
                Some(&id),
                Refusal::CodeTooLarge,
                format!("code passes the code bound of {} bytes", vector.code_bytes),
            ));
        }
        return Ok(Request::RunPython {
            id,
            code,
            timeout_ms,
        });
    }
    let (path, base64) = (path.expect("a write"), base64.expect("a write"));
    if !path_in_grammar(&path) {
        return Err(Answer::refused(
            Some(&id),
            Refusal::PathRefused,
            "the path is out of its grammar",
        ));
    }
    let too_large = || {
        Answer::refused(
            Some(&id),
            Refusal::FileTooLarge,
            format!(
                "the bytes pass the file bound of {} bytes",
                vector.file_bytes
            ),
        )
    };
    // The decoded length is judged on the text's length before a byte is
    // decoded, then exactly on the octets.
    if crate::base64::decoded_at_most(base64.len()) as u64 > vector.file_bytes + 2 {
        return Err(too_large());
    }
    let bytes = crate::base64::decode(&base64)
        .ok_or_else(|| malformed(Some(&id), "base64 is not standard base64 with padding"))?;
    if bytes.len() as u64 > vector.file_bytes {
        return Err(too_large());
    }
    Ok(Request::WriteFile {
        id,
        path,
        bytes,
        timeout_ms,
    })
}

/// **A cancel line** (contract section 5): `{"cancel":{"id":...,"by":...}}`
/// naming the request's `id` and a `by` of `cancel` or `unload`. Any other
/// line answers nothing, and is dropped.
pub fn parse_cancel(line: &[u8], id: &str) -> Option<By> {
    if duplicate_key(line).is_some() {
        return None;
    }
    let value: Value = serde_json::from_slice(line).ok()?;
    let outer = value.as_object()?;
    if outer.len() != 1 {
        return None;
    }
    let inner = outer.get("cancel")?.as_object()?;
    if inner.len() != 2 || inner.get("id")?.as_str()? != id {
        return None;
    }
    match inner.get("by")?.as_str()? {
        "cancel" => Some(By::Cancel),
        "unload" => Some(By::Unload),
        _ => None,
    }
}

/// **The first key a well-formed JSON text names twice in one object**, with
/// that object's depth (1 the outermost). `serde_json` keeps the last of two,
/// so the parse scans the raw text: each object's keys, decoded as JSON
/// strings, compared within that object.
fn duplicate_key(text: &[u8]) -> Option<(usize, String)> {
    // A stack of the open containers: an object's keys so far, or none for an
    // array; and whether the next string in the innermost object is a key.
    let mut stack: Vec<Option<HashSet<String>>> = Vec::new();
    let mut expect_key = false;
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            b'{' => {
                stack.push(Some(HashSet::new()));
                expect_key = true;
            }
            b'[' => {
                stack.push(None);
                expect_key = false;
            }
            b'}' | b']' => {
                stack.pop();
                expect_key = false;
            }
            b',' => expect_key = matches!(stack.last(), Some(Some(_))),
            b':' => expect_key = false,
            b'"' => {
                let start = at;
                at += 1;
                while at < text.len() && text[at] != b'"' {
                    at += if text[at] == b'\\' { 2 } else { 1 };
                }
                if expect_key {
                    let end = at.min(text.len() - 1);
                    let depth = stack.len();
                    let Ok(key) = serde_json::from_slice::<String>(&text[start..=end]) else {
                        return Some((depth, String::new()));
                    };
                    if let Some(Some(keys)) = stack.last_mut() {
                        if keys.contains(&key) {
                            return Some((depth, key));
                        }
                        keys.insert(key);
                    }
                    expect_key = false;
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

#[cfg(test)]
mod tests;
