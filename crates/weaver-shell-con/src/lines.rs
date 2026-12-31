//! **The lines** (`weaver-shell-con-Spec` section 8, contract sections 2, 3 and
//! 5): the request line's parse and its judgments in order, the cancel line,
//! and the answer line, written compactly as UTF-8 with no character escaped
//! but those JSON requires, and built to its room ([`crate::fit`]).

use std::collections::{HashSet, VecDeque};

use serde_json::Value;

use crate::config::Text;
use crate::fit::{self, Kept, Kind, Line};
use crate::list::Sha;
use crate::report::Tally;
use crate::start::Program;
use crate::write::WRITE_FILE;

/// **The request line's bound**, its newline excluded (contract section 4):
/// one message of the gate's channel, 65,536 bytes, in which the whole call
/// reaches the gate, and 1 KiB for this seam's own members.
pub const REQUEST_BOUND: usize = 66_560;
/// The most characters of a stray argument's name a refusal quotes.
const QUOTED_NAME: usize = 64;
/// The path grammar's bounds (contract section 2.2).
pub const PATH_MAX_BYTES: usize = 1_024;
pub const PATH_MAX_COMPONENTS: usize = 16;
pub const COMPONENT_MAX_BYTES: usize = 255;
/// `detail`'s bound: at most 1024 bytes of ASCII, shell-con's own text.
pub const DETAIL_MAX_BYTES: usize = 1_024;

/// The most a lay's or a save's `timeout_ms` may name. A copy of
/// `weaver-types`' `FILES_BOUND_MS`.
pub const FILES_BOUND_MS: u64 = 120_000;

/// One request, judged within its bounds: a call, which is a program with its
/// config or a write, which has none; or a lay or a save of the folder.
#[derive(Debug, Clone)]
pub enum Request<'a> {
    Program {
        id: String,
        program: &'a Program,
        code: String,
        timeout_ms: u64,
    },
    WriteFile {
        id: String,
        path: String,
        bytes: Vec<u8>,
        timeout_ms: u64,
    },
    /// `list` is `None` for an empty folder.
    Lay {
        id: String,
        list: Option<Sha>,
        timeout_ms: u64,
    },
    Save {
        id: String,
        timeout_ms: u64,
    },
}

impl Request<'_> {
    pub fn id(&self) -> &str {
        match self {
            Request::Program { id, .. }
            | Request::WriteFile { id, .. }
            | Request::Lay { id, .. }
            | Request::Save { id, .. } => id,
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
    ToolUnknown,
    ArgumentsRefused,
    PathRefused,
    FolderFull,
    Busy,
    Stopping,
    NotLaid,
    AlreadyLaid,
}

impl Refusal {
    pub fn word(self) -> &'static str {
        match self {
            Refusal::RequestMalformed => "request_malformed",
            Refusal::RequestLate => "request_late",
            Refusal::RequestTooLarge => "request_too_large",
            Refusal::TimeoutRefused => "timeout_refused",
            Refusal::ToolUnknown => "tool_unknown",
            Refusal::ArgumentsRefused => "arguments_refused",
            Refusal::PathRefused => "path_refused",
            Refusal::FolderFull => "folder_full",
            Refusal::Busy => "busy",
            Refusal::Stopping => "stopping",
            Refusal::NotLaid => "not_laid",
            Refusal::AlreadyLaid => "already_laid",
        }
    }
}

/// `errored`'s words, shell-con's own (contract section 3): a call's, and the
/// store's, which a lay and a save answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    CgroupFailed,
    LayerFailed,
    StartFailed,
    WriteFailed,
    Files(crate::store::Word),
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::CgroupFailed => "cgroup_failed",
            Fault::LayerFailed => "layer_failed",
            Fault::StartFailed => "start_failed",
            Fault::WriteFailed => "write_failed",
            Fault::Files(word) => word.as_str(),
        }
    }
}

/// Who ended a program's request before its own end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Clock,
    Cancel,
    Unload,
    /// A process of the program was killed for passing the limit on its
    /// memory. The answer's alone: no cancel line names it.
    Memory,
}

impl By {
    pub fn word(self) -> &'static str {
        match self {
            By::Clock => "clock",
            By::Cancel => "cancel",
            By::Unload => "unload",
            By::Memory => "memory",
        }
    }
}

/// What a drain keeps of one pipe, up to a bound, counting the rest.
pub trait Capture {
    /// Keep of `bytes` what the bound leaves to be kept, and count the rest
    /// as dropped.
    fn take(&mut self, bytes: &[u8], bound: u64);
}

/// **Stdout's capture: the first bytes it wrote.**
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Head {
    pub kept: Vec<u8>,
    pub dropped: u64,
}

impl Capture for Head {
    fn take(&mut self, bytes: &[u8], bound: u64) {
        let room = usize::try_from(bound)
            .unwrap_or(usize::MAX)
            .saturating_sub(self.kept.len());
        let kept = bytes.len().min(room);
        self.kept.extend_from_slice(&bytes[..kept]);
        self.dropped += (bytes.len() - kept) as u64;
    }
}

/// **Stderr's capture: the last bytes it wrote**, since an error's last line
/// is the one that matters. A ring, so a read moves only the bytes it brings
/// and the ones they push out, and never holds more than the bound.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tail {
    pub kept: VecDeque<u8>,
    pub dropped: u64,
}

impl Capture for Tail {
    fn take(&mut self, bytes: &[u8], bound: u64) {
        let bound = usize::try_from(bound).unwrap_or(usize::MAX);
        let skipped = bytes.len().saturating_sub(bound);
        let new = &bytes[skipped..];
        let pushed = (self.kept.len() + new.len()).saturating_sub(bound);
        self.kept.drain(..pushed);
        self.kept.extend(new);
        self.dropped += (skipped + pushed) as u64;
    }
}

/// How a program ended on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Exit(i32),
    Signal(i32),
}

/// One answer to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Ran {
        id: String,
        ended: Ended,
        stdout: Head,
        stderr: Tail,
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
        stdout: Head,
        stderr: Tail,
        wall_ms: u64,
    },
    Laid {
        id: String,
        files: u64,
        bytes: u64,
    },
    Saved {
        id: String,
        list: Sha,
        files: u64,
        bytes: u64,
        skipped: u64,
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

    /// **The answer line**, compact UTF-8 ending in one newline, **built to
    /// its room under `answer_bytes`** and never built and then cut.
    /// `serde_json` escapes the quote, the backslash and the control
    /// characters and writes every other character as its own bytes (section
    /// 8). A result's or a kill's streams are cut to what the object's other
    /// members leave them, and another answer's one long text is shortened.
    /// `None` where no cut fits, which no bound of the range comes to.
    pub fn line(&self, answer_bytes: u64) -> Option<Line> {
        self.line_counted(answer_bytes, None)
    }

    /// [`Answer::line`] of a `result` or a `killed`, its object ending in the
    /// `tally` of the files the call changed, inside the same room.
    pub fn line_counted(&self, answer_bytes: u64, tally: Option<Tally>) -> Option<Line> {
        let tally = tally.map(Tally::members).unwrap_or_default();
        match self {
            Answer::Ran {
                id,
                ended,
                stdout,
                stderr,
                wall_ms,
            } => {
                let end = match ended {
                    Ended::Exit(code) => format!("\"exit\":{code}"),
                    Ended::Signal(signal) => format!("\"signal\":{signal}"),
                };
                let lead = format!("\"id\":{},{end}", string(id));
                let tail = format!("\"wall_ms\":{wall_ms}{tally}");
                streamed(Kind::Result, &lead, stdout, stderr, &tail, answer_bytes)
            }
            Answer::Killed {
                id,
                by,
                stdout,
                stderr,
                wall_ms,
            } => {
                let lead = format!("\"id\":{},\"by\":{}", string(id), string(by.word()));
                let tail = format!("\"wall_ms\":{wall_ms}{tally}");
                streamed(Kind::Killed, &lead, stdout, stderr, &tail, answer_bytes)
            }
            Answer::Wrote {
                id,
                path,
                bytes,
                sha256,
            } => {
                // The path's end is kept, the file's own name.
                shortened(Kind::Result, path, true, answer_bytes, |part, gone| {
                    let count = count("path_dropped", gone);
                    format!(
                        "{{\"id\":{},\"path\":{}{count},\"bytes\":{bytes},\"sha256\":{}{tally}}}",
                        string(id),
                        string(part),
                        string(sha256),
                    )
                })
            }
            Answer::Refused { id, word, detail } => {
                let id = id.as_deref().map_or_else(|| "null".to_owned(), string);
                said(Kind::Refused, &id, word.word(), detail, answer_bytes)
            }
            Answer::Errored { id, word, detail } => said(
                Kind::Errored,
                &string(id),
                word.word(),
                detail,
                answer_bytes,
            ),
            Answer::Laid { id, files, bytes } => Line::judged(
                Kind::Laid,
                &format!(
                    "{{\"id\":{},\"files\":{files},\"bytes\":{bytes}}}",
                    string(id)
                ),
                answer_bytes,
            ),
            Answer::Saved {
                id,
                list,
                files,
                bytes,
                skipped,
            } => Line::judged(
                Kind::Saved,
                &format!(
                    "{{\"id\":{},\"list\":\"{list}\",\"files\":{files},\"bytes\":{bytes},\"skipped\":{skipped}}}",
                    string(id)
                ),
                answer_bytes,
            ),
        }
    }
}

/// `text` as one JSON string.
fn string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// The member that counts a shortened text's bytes gone, where any are.
fn count(member: &str, gone: Option<usize>) -> String {
    gone.map_or_else(String::new, |gone| format!(",\"{member}\":{gone}"))
}

/// A `refused` or an `errored`, its `detail`'s start kept, where a sentence
/// says what failed. `id` is rendered.
fn said(kind: Kind, id: &str, word: &str, detail: &str, answer_bytes: u64) -> Option<Line> {
    let detail = bounded_detail(detail);
    shortened(kind, &detail, false, answer_bytes, |part, gone| {
        let count = count("detail_dropped", gone);
        format!(
            "{{\"id\":{id},\"word\":{},\"detail\":{}{count}}}",
            string(word),
            string(part),
        )
    })
}

/// **An answer with one long text**, `text` whole where its object fits, and
/// otherwise cut on a whole character to what the other members leave it,
/// its end kept where `end`, the bytes gone counted by `object`. The count is
/// costed at the digits of the whole text's length, which no cut passes.
fn shortened(
    kind: Kind,
    text: &str,
    end: bool,
    answer_bytes: u64,
    object: impl Fn(&str, Option<usize>) -> String,
) -> Option<Line> {
    if let Some(whole) = Line::judged(kind, &object(text, None), answer_bytes) {
        return Some(whole);
    }
    let left = kind
        .room(answer_bytes)
        .checked_sub(fit::rendered(&object("", Some(text.len()))))?;
    let unit = |c: char| (fit::cost_twice(c), c.len_utf8());
    let part = if end {
        let kept = fit::keep(text.chars().rev().map(unit), left);
        &text[text.len() - kept.size..]
    } else {
        &text[..fit::keep(text.chars().map(unit), left).size]
    };
    let cut = object(part, Some(text.len() - part.len()));
    Line::judged(kind, &cut, answer_bytes)
}

/// Whether a captured stream crosses as text (contract section 3): no control
/// character but tab, line feed and carriage return.
fn is_text(text: &str) -> bool {
    text.chars()
        .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
}

/// One stream as an answer carries it.
struct Stream<'a> {
    name: &'static str,
    /// The bytes it may hand on.
    bytes: &'a [u8],
    /// The same as text, where it crosses as the plain member.
    text: Option<&'a str>,
    /// The bytes of the program's output that are not among them.
    dropped: u64,
    /// Whether a cut keeps the end: stderr's.
    end: bool,
}

impl<'a> Stream<'a> {
    /// **Judged plain or `_base64` on the bytes the drain kept.** Where it
    /// dropped some, its edge may stand inside a character: at most 3 bytes
    /// of that character are dropped here, and only where that makes the rest
    /// text. They count as dropped.
    fn judged(name: &'static str, kept: &'a [u8], dropped: u64, end: bool) -> Self {
        let whole = if dropped == 0 {
            kept
        } else if end {
            let tail = kept.iter().take(3).take_while(|b| **b & 0xc0 == 0x80);
            &kept[tail.count()..]
        } else {
            match std::str::from_utf8(kept) {
                // No length: the bytes end inside a character.
                Err(error) if error.error_len().is_none() => &kept[..error.valid_up_to()],
                _ => kept,
            }
        };
        match std::str::from_utf8(whole).ok().filter(|text| is_text(text)) {
            Some(text) => Stream {
                name,
                bytes: whole,
                text: Some(text),
                dropped: dropped + (kept.len() - whole.len()) as u64,
                end,
            },
            None => Stream {
                name,
                bytes: kept,
                text: None,
                dropped,
                end,
            },
        }
    }

    /// The member holding `size` of its bytes: the first, or for stderr the
    /// last.
    fn member(&self, size: usize) -> String {
        let from = if self.end { self.bytes.len() - size } else { 0 };
        match self.text {
            Some(text) => format!("\"{}\":{}", self.name, string(&text[from..from + size])),
            None => format!(
                "\"{}_base64\":\"{}\"",
                self.name,
                crate::base64::encode(&self.bytes[from..from + size])
            ),
        }
    }

    /// The program's bytes an answer that keeps `size` of these does not
    /// carry.
    fn dropped_at(&self, size: usize) -> u64 {
        self.dropped
            .saturating_add((self.bytes.len() - size) as u64)
    }

    /// **What `room` bytes of the message keep of the stream.** A text is cut
    /// on a character, each costing what it takes escaped inside the object
    /// and again inside the message. A `_base64` stream is cut on a group of
    /// 3 of its own bytes, four characters no escape touches, counted from
    /// the end that is kept, so what is kept decodes alone.
    fn kept(&self, room: usize) -> Option<Kept> {
        let unit = |c: char| (fit::cost_twice(c), c.len_utf8());
        let group = |group: &[u8]| (4, group.len());
        match self.text {
            Some(text) if self.end => self.most(text.chars().rev().map(unit), room),
            Some(text) => self.most(text.chars().map(unit), room),
            None if self.end => self.most(self.bytes.rchunks(3).map(group), room),
            None => self.most(self.bytes.chunks(3).map(group), room),
        }
    }

    /// **The most whole units, from the first, that fit `room`**: the whole
    /// stream where it fits, and otherwise the longest cut whose units and
    /// whose count's added digits together cost at most `room`.
    ///
    /// Every cut is judged, and the longest that fits is kept: keeping one
    /// more unit can shorten the count, so a cut may fit where a shorter one
    /// does not. The walk ends at the first unit that passes `room` by the
    /// units alone, so it reads at most `room` units of cost. `None` where
    /// not even the empty cut fits.
    fn most(&self, units: impl Iterator<Item = (usize, usize)>, room: usize) -> Option<Kept> {
        let mut longest = None;
        let (mut cost, mut size) = (0, 0);
        for (unit_cost, unit_size) in units {
            // Short of this unit, the stream is cut at `size`.
            let charged = cost + digits(self.dropped_at(size)) - digits(self.dropped);
            if charged <= room {
                longest = Some(Kept {
                    size,
                    cost: charged,
                    whole: false,
                });
            }
            cost += unit_cost;
            size += unit_size;
            if cost > room {
                return longest;
            }
        }
        Some(Kept {
            size,
            cost,
            whole: true,
        })
    }
}

/// The decimal digits of `count`, as JSON writes it.
fn digits(count: u64) -> usize {
    count.checked_ilog10().map_or(1, |log| log as usize + 1)
}

/// **A `result` or a `killed` with its two streams** (`weaver-shell-con-Spec`
/// section 8): the object with both streams empty and both counts as the
/// drain left them is costed first. Of what is left each stream is sure of
/// half, and takes what the other does not use. A stream that is cut pays
/// from its own share for the digits its count gains, and its cut bytes are
/// added to that count, so kept and dropped together are what the program
/// wrote.
fn streamed(
    kind: Kind,
    lead: &str,
    stdout: &Head,
    stderr: &Tail,
    tail: &str,
    answer_bytes: u64,
) -> Option<Line> {
    let (first, second) = stderr.kept.as_slices();
    let joined = [first, second].concat();
    let out = Stream::judged("stdout", &stdout.kept, stdout.dropped, false);
    let err = Stream::judged("stderr", &joined, stderr.dropped, true);
    let object = |head: usize, end: usize, out_dropped: u64, err_dropped: u64| {
        format!(
            "{{{lead},{},{},\"stdout_dropped\":{out_dropped},\"stderr_dropped\":{err_dropped},{tail}}}",
            out.member(head),
            err.member(end),
        )
    };
    let frame = fit::rendered(&object(0, 0, out.dropped, err.dropped));
    let left = kind.room(answer_bytes).checked_sub(frame)?;
    let alone = err.kept(left)?;
    let head = out.kept(fit::head_room(left, &alone))?;
    let tail = err.kept(left - head.cost)?;
    let built = object(
        head.size,
        tail.size,
        out.dropped_at(head.size),
        err.dropped_at(tail.size),
    );
    Line::judged(kind, &built, answer_bytes)
}

/// `detail` held to its bound: printable ASCII and space alone, at most 1024
/// bytes. It is shell-con's own text, so a byte past either is shell-con's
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
/// in this order: the line's shape, one object with the one member `call`,
/// `lay` or `save`, holding that request's members, each once
/// (`request_malformed`, with the `id` where it reads). A call's members are
/// `id`, `tool`, `arguments` and `timeout_ms`; then `tool_unknown`,
/// `timeout_refused`, the arguments by the tool's own members
/// (`arguments_refused`), and for a write `path_refused`. A lay's are `id`,
/// `list` and `timeout_ms`, a save's `id` and `timeout_ms`, and each then
/// `timeout_refused`. The line's bound is judged at the read, before this
/// (`request_too_large`).
pub fn parse_request<'a>(
    line: &[u8],
    clock_max_ms: u64,
    programs: &'a [Program],
    writes: bool,
) -> Result<Request<'a>, Answer> {
    let malformed =
        |id: Option<&str>, detail: &str| Answer::refused(id, Refusal::RequestMalformed, detail);
    let value: Value = serde_json::from_slice(line)
        .map_err(|_| malformed(None, "the line is not one JSON value"))?;
    let duplicates = duplicate_keys(line);
    // A key named twice in the outer object, or `id` named twice, leaves no
    // one `id` to read, whatever else is named twice before it.
    if duplicates
        .iter()
        .any(|(depth, key)| *depth == 1 || (*depth == 2 && key == "id"))
    {
        return Err(malformed(None, "the line names a key twice"));
    }
    let Value::Object(outer) = value else {
        return Err(malformed(None, "the line is not an object"));
    };
    let (1, Some((kind, inner))) = (outer.len(), outer.into_iter().next()) else {
        return Err(malformed(None, "the line's one member is not a request"));
    };
    let members: &[&str] = match kind.as_str() {
        "call" => &["id", "tool", "arguments", "timeout_ms"],
        "lay" => &["id", "list", "timeout_ms"],
        "save" => &["id", "timeout_ms"],
        _ => return Err(malformed(None, "the line's one member is not a request")),
    };
    let Value::Object(inner) = inner else {
        return Err(malformed(None, "the request is not an object"));
    };
    let id = match inner.get("id") {
        Some(Value::String(id)) if id_shaped(id) => Some(id.clone()),
        _ => None,
    };
    let refuse = |detail: &str| malformed(id.as_deref(), detail);
    if !duplicates.is_empty() {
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
    let refused = |word: Refusal, detail: String| Answer::refused(Some(&id), word, detail);
    let clock = |most: u64| match inner["timeout_ms"].as_u64() {
        Some(ms) if (1..=most).contains(&ms) => Ok(ms),
        _ => Err(refused(
            Refusal::TimeoutRefused,
            format!("timeout_ms is not an integer from 1 to {most}"),
        )),
    };
    if kind == "save" {
        let timeout_ms = clock(FILES_BOUND_MS)?;
        return Ok(Request::Save { id, timeout_ms });
    }
    if kind == "lay" {
        let list = match &inner["list"] {
            Value::Null => None,
            Value::String(text) => Some(
                Sha::parse(text.as_bytes())
                    .ok_or_else(|| refuse("the list is not a sha256 nor null"))?,
            ),
            _ => return Err(refuse("the list is not a sha256 nor null")),
        };
        let timeout_ms = clock(FILES_BOUND_MS)?;
        return Ok(Request::Lay {
            id,
            list,
            timeout_ms,
        });
    }
    let text = |name: &str| match &inner[name] {
        Value::String(text) => Ok(text.as_str()),
        _ => Err(malformed(Some(&id), &format!("{name} is not a string"))),
    };
    let tool = text("tool")?;
    let text = text("arguments")?;
    let program = programs.iter().find(|program| program.config.tool == tool);
    if program.is_none() && !(writes && tool == WRITE_FILE) {
        return Err(refused(
            Refusal::ToolUnknown,
            "shell-con was not started with a tool of that name".to_owned(),
        ));
    }
    let timeout_ms = clock(clock_max_ms)?;
    let of_arguments = |why| refused(Refusal::ArgumentsRefused, why);
    if let Some(program) = program {
        let [code] = arguments(text, tool, [program.config.argument]).map_err(of_arguments)?;
        // An argument of a command ends at a NUL, so a text that holds one
        // could not reach the program whole.
        if program.config.text == Text::Argument && code.contains('\0') {
            return Err(of_arguments(format!(
                "the {} holds a NUL",
                program.config.argument
            )));
        }
        return Ok(Request::Program {
            id,
            program,
            code,
            timeout_ms,
        });
    }
    let [path, content] = arguments(text, tool, ["path", "content"]).map_err(of_arguments)?;
    if !path_in_grammar(&path) {
        return Err(refused(
            Refusal::PathRefused,
            "the path is out of its grammar".to_owned(),
        ));
    }
    Ok(Request::WriteFile {
        id,
        path,
        bytes: content.into_bytes(),
        timeout_ms,
    })
}

/// **The model's arguments by `tool`'s own members**: one JSON object holding
/// each of `named` once, a string, and no other. The reason quotes no value,
/// and a stray member's name only within a short bound and in printable
/// ASCII, since both are the model's own text.
fn arguments<const N: usize>(
    text: &str,
    tool: &str,
    named: [&str; N],
) -> Result<[String; N], String> {
    let Ok(Value::Object(mut members)) = serde_json::from_str(text) else {
        return Err("the arguments are not one JSON object of text".to_owned());
    };
    if !duplicate_keys(text.as_bytes()).is_empty() {
        return Err("the arguments name a member twice".to_owned());
    }
    if let Some(stray) = members.keys().find(|key| !named.contains(&key.as_str())) {
        let quoted: String = stray
            .chars()
            .take(QUOTED_NAME)
            .map(|c| if c.is_ascii_graphic() { c } else { '?' })
            .collect();
        return Err(format!(
            "the arguments carry a member {tool} does not take: {quoted}"
        ));
    }
    let mut out = [const { String::new() }; N];
    for (slot, name) in out.iter_mut().zip(named) {
        let Some(Value::String(value)) = members.remove(name) else {
            return Err(format!("the arguments carry no {name} string"));
        };
        *slot = value;
    }
    Ok(out)
}

/// **A cancel line** (contract section 5): `{"cancel":{"id":...,"by":...}}`
/// naming the request's `id` and a `by` of `cancel` or `unload`. Any other
/// line answers nothing, and is dropped.
pub fn parse_cancel(line: &[u8], id: &str) -> Option<By> {
    if !duplicate_keys(line).is_empty() {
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

/// **The keys a well-formed JSON text names twice in one object**, each with
/// that object's depth (1 the outermost). `serde_json` keeps the last of two,
/// so the parse scans the raw text: each object's keys, decoded as JSON
/// strings, compared within that object.
fn duplicate_keys(text: &[u8]) -> Vec<(usize, String)> {
    let mut twice = Vec::new();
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
                        twice.push((depth, String::new()));
                        return twice;
                    };
                    if let Some(Some(keys)) = stack.last_mut() {
                        if keys.contains(&key) {
                            twice.push((depth, key));
                        } else {
                            keys.insert(key);
                        }
                    }
                    expect_key = false;
                }
            }
            _ => {}
        }
        at += 1;
    }
    twice
}

#[cfg(test)]
mod tests;
