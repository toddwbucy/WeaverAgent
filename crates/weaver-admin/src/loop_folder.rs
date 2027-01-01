//! **The loops admin finds laid**, per `weaver-admin-Spec` section 4 (several
//! loops, by name): the agent's own folder beside the config base holds,
//! where the operator laid any, the loop folder `loop/`, and in it up to
//! `LOOPS_LAID` (8) loops, each a wire file `<name>.py` beside its decode cap
//! `<name>.cap`. Admin judges every piece on its descriptor, reads each file
//! once and carries each loop's name, path, digest and cap on the enter.
//! Where no loop folder stands, or it holds no loop, the judgment answers
//! none: a serving load refuses `ConfigInvalid` naming `loop` (`judge_loop`).
//!
//! **`install-loop` lays one loop and `read-loop` reads one back or lists
//! them**, per the same section: the install reads the operator contract's
//! frame (section 8.9, version 10) from its standard input, its line naming
//! the loop and its cap, judges it, replaces that name's two files
//! atomically, the cap first, and judges the loop again with this module's
//! own judge; the read is that judge, returning the bytes it read and the
//! file's modification time, and the list is the judge of every laid loop.
//! `loop/wires.py`, the one wire file of the retired layout, is refused by
//! name, since no old layout is carried forward.

use std::io::{BufRead as _, Read as _, Write as _};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::{MetadataExt, PermissionsExt as _};
use std::path::{Path, PathBuf};

use nix::errno::Errno;
use nix::fcntl::OFlag;
use sha2::{Digest as _, Sha256};
use weaver_types::laid_loop::{
    DECODES_DEFAULT, LOOPS_LAID, LaidLoop, ListedLoop, decodes_admitted, name_admitted,
};
use weaver_types::{LoopInput, WiresElection};

/// The loop folder's name in the agent's own folder.
pub(crate) const LOOP_FOLDER: &str = "loop";
/// The wire file's ending: a loop `<name>` is laid as `<name>.py`.
pub(crate) const WIRE_SUFFIX: &str = ".py";
/// The decode cap's ending: `<name>.cap` beside the wire file.
pub(crate) const CAP_SUFFIX: &str = ".cap";
/// The one wire file of the retired layout, refused by name.
pub(crate) const RETIRED_WIRE_FILE: &str = "wires.py";
/// The most bytes a wire file may hold.
pub(crate) const WIRE_FILE_BOUND: u64 = 256 * 1024;
/// The most bytes a cap file may hold: two digits and a newline.
pub(crate) const CAP_FILE_BOUND: u64 = 3;
/// The loop folder's mode: root's, listed and passed by the agent's group.
pub(crate) const LOOP_FOLDER_MODE: u32 = 0o750;
/// The wire file's and the cap file's mode: root's, read by the agent's group.
pub(crate) const WIRE_FILE_MODE: u32 = 0o640;
/// The most bytes the frame's line may hold, its newline included.
pub(crate) const FRAME_LINE_BOUND: u64 = 4096;
/// The longest an install waits for its whole frame and the end of its
/// input, from its start (Spec section 4): past it, `frame`.
pub(crate) const INPUT_BOUND: std::time::Duration = std::time::Duration::from_secs(30);

/// A loop's wire file's name in the loop folder.
pub(crate) fn wire_file(name: &str) -> String {
    format!("{name}{WIRE_SUFFIX}")
}

/// A loop's cap file's name in the loop folder.
pub(crate) fn cap_file(name: &str) -> String {
    format!("{name}{CAP_SUFFIX}")
}

/// An install's temporary file for `file`, renamed over it.
fn partial_of(file: &str) -> String {
    format!(".{file}.partial")
}

/// **What in a frame's read failed**, for every frame this module reads: the
/// loop's install maps it into `LoopInput`, and the other frames into their
/// own causes, so no cause a frame cannot produce reaches their judges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameFault {
    /// The frame's line, or the count of the bytes after it.
    Frame,
    /// The bytes' sha256 against the line's.
    Digest,
    /// Bytes that are not UTF-8, or that hold a NUL.
    Encoding,
}

impl From<FrameFault> for LoopInput {
    fn from(fault: FrameFault) -> LoopInput {
        match fault {
            FrameFault::Frame => LoopInput::Frame,
            FrameFault::Digest => LoopInput::Digest,
            FrameFault::Encoding => LoopInput::Encoding,
        }
    }
}

// The loop this act named, for its final `admin.log` line.
thread_local! {
    static NAMED: std::cell::RefCell<Option<(String, Option<u8>)>> =
        const { std::cell::RefCell::new(None) };
}

/// **The loop this act named noted**: the name, and an install's cap.
pub(crate) fn note_named(name: &str, cap: Option<u8>) {
    NAMED.with(|named| *named.borrow_mut() = Some((name.to_string(), cap)));
}

/// The loop this act named, the note taken, so the final line names it once.
pub(crate) fn take_named() -> Option<(String, Option<u8>)> {
    NAMED.with(|named| named.borrow_mut().take())
}

/// **A loop's name and decode cap, as an install's line names them**, the
/// cap [`DECODES_DEFAULT`] where the line names none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub name: String,
    pub max_decodes: u8,
}

/// **The install's standard input, read straight from its descriptor**: no
/// buffer of its own, so nothing past what the frame's read asks is taken
/// from the descriptor, and no read waits past the deadline, which answers
/// `TimedOut`. The descriptor is borrowed, never closed.
pub(crate) struct Input<'a> {
    fd: BorrowedFd<'a>,
    deadline: std::time::Instant,
    /// The longest one read waits, where it is less than the deadline's rest.
    still: Option<std::time::Duration>,
}

impl<'a> Input<'a> {
    pub(crate) fn new(fd: BorrowedFd<'a>, bound: std::time::Duration) -> Input<'a> {
        Input {
            fd,
            deadline: std::time::Instant::now() + bound,
            still: None,
        }
    }

    /// An input read for `bound` at most, no one read of it waiting longer
    /// than `still`: `replay`'s (Spec section 4.2).
    pub(crate) fn standing_still(
        fd: BorrowedFd<'a>,
        still: std::time::Duration,
        bound: std::time::Duration,
    ) -> Input<'a> {
        Input {
            still: Some(still),
            ..Input::new(fd, bound)
        }
    }
}

impl std::io::Read for Input<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        let deadline = self.still.map_or(self.deadline, |still| {
            self.deadline.min(std::time::Instant::now() + still)
        });
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            let millis = u16::try_from(left.as_millis().max(1)).unwrap_or(u16::MAX);
            let mut ready = [PollFd::new(self.fd, PollFlags::POLLIN)];
            match poll(&mut ready, PollTimeout::from(millis)) {
                Ok(0) => continue,
                Ok(_) => {}
                Err(Errno::EINTR) => continue,
                Err(e) => return Err(e.into()),
            }
            match nix::unistd::read(self.fd, buffer) {
                Ok(n) => return Ok(n),
                Err(Errno::EINTR | Errno::EAGAIN) => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// **A laid loop judged and read**: its name, the election the enter
/// carries, the bytes read through the judged descriptor, the wire file's
/// modification time in seconds since the epoch, read from the same
/// descriptor, and the decode cap its cap file holds.
#[derive(Debug)]
pub(crate) struct Judged {
    pub name: String,
    pub election: WiresElection,
    pub bytes: Vec<u8>,
    pub modified: i64,
    pub max_decodes: u8,
}

impl Judged {
    /// `laid`, the modification time in UTC, RFC 3339 to the second.
    pub(crate) fn laid(&self) -> String {
        rfc3339_seconds(self.modified)
    }

    /// The loop as the enter and the `load` event carry it.
    pub(crate) fn laid_loop(&self) -> LaidLoop {
        LaidLoop {
            name: self.name.clone(),
            file: self.election.file.clone(),
            sha256: self.election.sha256.clone(),
            max_decodes: self.max_decodes,
        }
    }

    /// The loop as `read-loop`'s list names it, no bytes.
    pub(crate) fn listed(&self) -> ListedLoop {
        ListedLoop {
            name: self.name.clone(),
            sha256: self.election.sha256.clone(),
            bytes: self.bytes.len() as u64,
            laid: self.laid(),
            max_decodes: self.max_decodes,
        }
    }
}

/// An instant in UTC, RFC 3339 to the second, by the crate's one calendar.
pub(crate) fn rfc3339_seconds(seconds: i64) -> String {
    let millis = crate::channel::rfc3339_millis(seconds.saturating_mul(1000));
    // A whole second renders `.000Z`, which this form leaves out.
    format!("{}Z", millis.trim_end_matches("Z").trim_end_matches(".000"))
}

/// **The frame an install reads**: the bytes and the sha256 its line named,
/// judged.
#[derive(Debug)]
pub(crate) struct Frame {
    pub sha256: String,
    pub bytes: Vec<u8>,
}

/// **The frame's line, read byte for byte**: exactly
/// `{"length":N,"sha256":"<hex>"}`, `N` a decimal integer from 1 to `bound`
/// with no leading zero, `<hex>` 64 lowercase hex characters, and nothing
/// else, so the one form the service writes is the one form admitted.
fn frame_line(line: &[u8], bound: u64) -> Option<(u64, String)> {
    frame_line_ending(line, bound, br#""}"#)
}

/// [`frame_line`] with what follows the digest named: `"}` for the one form,
/// `","form":"state"}` for `install-state`'s state form.
pub(crate) fn frame_line_ending(line: &[u8], bound: u64, ending: &[u8]) -> Option<(u64, String)> {
    let (length, sha256, rest) = frame_head(line, bound)?;
    (rest == ending).then_some((length, sha256))
}

/// **A frame line's head**, `{"length":N,"sha256":"<hex>`, judged as
/// [`frame_line`] judges it, with what follows the digest's last character.
fn frame_head(line: &[u8], bound: u64) -> Option<(u64, String, &[u8])> {
    let rest = line.strip_prefix(br#"{"length":"#)?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let (number, rest) = rest.split_at(digits);
    if number.is_empty() || (number[0] == b'0') || number.len() > 7 {
        return None;
    }
    let length: u64 = std::str::from_utf8(number).ok()?.parse().ok()?;
    if !(1..=bound).contains(&length) {
        return None;
    }
    let rest = rest.strip_prefix(br#","sha256":""#)?;
    let hex = rest.get(..64)?;
    if !hex.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    Some((length, String::from_utf8(hex.to_vec()).ok()?, &rest[64..]))
}

/// **An install's line, read byte for byte** (`weaver-admin-Spec` section
/// 4, several loops, by name): exactly
/// `{"length":N,"sha256":"<hex>","name":"<name>"}`, or with
/// `,"max_decodes":C` before the closing brace, the head as [`frame_line`]
/// judges it. A line of another shape is `Frame`; then a name outside
/// `[a-z0-9-]{1,64}` is `Name`, then a cap that is not the decimal spelling
/// of 1 to 63 with no leading zero is `Cap`.
fn loop_frame_line(line: &[u8]) -> Result<(u64, String, Named), LoopInput> {
    let (length, sha256, rest) = frame_head(line, WIRE_FILE_BOUND).ok_or(LoopInput::Frame)?;
    let rest = rest
        .strip_prefix(br#"","name":""#)
        .ok_or(LoopInput::Frame)?;
    let close = rest
        .iter()
        .position(|b| *b == b'"')
        .ok_or(LoopInput::Frame)?;
    let (name, tail) = (&rest[..close], &rest[close + 1..]);
    let cap = if tail == b"}" {
        None
    } else {
        let digits = tail
            .strip_prefix(br#","max_decodes":"#)
            .and_then(|digits| digits.strip_suffix(b"}"))
            .filter(|digits| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
            .ok_or(LoopInput::Frame)?;
        Some(digits)
    };
    let name = std::str::from_utf8(name)
        .ok()
        .filter(|name| name_admitted(name))
        .ok_or(LoopInput::Name)?
        .to_string();
    let max_decodes = match cap {
        None => DECODES_DEFAULT,
        Some(digits) => std::str::from_utf8(digits)
            .ok()
            .filter(|digits| !digits.starts_with('0'))
            .and_then(|digits| digits.parse::<u64>().ok())
            .filter(|cap| decodes_admitted(*cap))
            .and_then(|cap| u8::try_from(cap).ok())
            .ok_or(LoopInput::Cap)?,
    };
    Ok((length, sha256, Named { name, max_decodes }))
}

/// **The install's input judged**, per `weaver-admin-Spec` section 4, step
/// 1: the line within its bound and of its one form, naming the loop and its
/// cap, then exactly its count of bytes and the end of input, reading at
/// most one byte past either; then the digest; then the text. The first
/// part that fails is the cause.
pub(crate) fn read_loop_frame(input: impl std::io::Read) -> Result<(Frame, Named), LoopInput> {
    read_frame_judged(input, loop_frame_line)
}

/// **A frame of the one form** `{"length":N,"sha256":"<hex>"}`, its count
/// at most `bound`: `gate-adopt` reads it at its own bound of 64 KiB
/// (`weaver-admin-Spec` section 4, gate-con's enrollment).
pub(crate) fn read_frame_within(
    input: impl std::io::Read,
    bound: u64,
) -> Result<Frame, FrameFault> {
    read_frame_judged(input, |line| {
        frame_line(line, bound)
            .map(|(n, h)| (n, h, ()))
            .ok_or(FrameFault::Frame)
    })
    .map(|(frame, ())| frame)
}

/// **Which of `install-state`'s two forms a frame's line took** (`weaver-admin-Spec`
/// section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeedForm {
    /// `{"length":N,"sha256":"<hex>"}`, `N` from 1 to `prompt_bound`: the
    /// bytes are the prompt's text.
    Prompt,
    /// `{"length":N,"sha256":"<hex>","form":"state"}`, `N` from 1 to the
    /// state form's frame bound: the bytes are one object of `prompt` then
    /// `entries`.
    State,
}

/// **`install-state`'s frame**, read as [`read_frame_within`] reads one, its line
/// either form, each at its own bound (`weaver-admin-Spec` section 4).
pub(crate) fn read_seed_frame(
    input: impl std::io::Read,
    prompt_bound: u64,
) -> Result<(Frame, SeedForm), FrameFault> {
    read_frame_judged(input, |line| {
        frame_line(line, prompt_bound)
            .map(|(n, h)| (n, h, SeedForm::Prompt))
            .or_else(|| {
                frame_line_ending(
                    line,
                    weaver_types::write_grammar::SEED_FRAME_BOUND as u64,
                    br#"","form":"state"}"#,
                )
                .map(|(n, h)| (n, h, SeedForm::State))
            })
            .ok_or(FrameFault::Frame)
    })
}

/// **`install-tables`' frame** (`weaver-admin-operator-contract` section
/// 8.18), read as [`read_frame_judged`] reads one: its line exactly
/// `{"length":N,"sha256":"<hex>","form":"tables"}`, `N` from 1 to the state
/// form's frame bound.
pub(crate) fn read_tables_frame(input: impl std::io::Read) -> Result<Frame, FrameFault> {
    read_frame_judged(input, |line| {
        frame_line_ending(
            line,
            weaver_types::write_grammar::SEED_FRAME_BOUND as u64,
            br#"","form":"tables"}"#,
        )
        .map(|(n, h)| (n, h, ()))
        .ok_or(FrameFault::Frame)
    })
    .map(|(frame, ())| frame)
}

/// **`lay-schema`'s frame's line, read byte for byte**, per
/// `weaver-admin-Spec` section 4, the schema, laid: exactly
/// `{"length":N,"sha256":"<hex>","form":"schema","version":V,"origin":"<string>"}`,
/// `N` from 1 to the schema file's bound, `V` a decimal integer with no
/// leading zero under `[state-schema]`'s `version` rule, and `<string>` a JSON
/// string under its `origin` rule, spelled as the service spells it, its one
/// escape for each `"` and `\`, so the one form the service writes is the one
/// form admitted. A frame the service writes on a version 9 connection ends
/// `,"routes":"required"}` instead (`weaver-admin-operator-contract` section
/// 8.16, the planning seat's answer of 2026-12-17), which the third member
/// of what is said answers; an origin's own `"` is escaped, so no origin's
/// spelling ends so.
fn schema_frame_line(line: &[u8]) -> Option<(u64, String, SchemaFrameSaid)> {
    const FORM: &[u8] = br#"","form":"schema","version":"#;
    let at = line.windows(FORM.len()).position(|window| window == FORM)?;
    let mut head = line[..at].to_vec();
    head.extend_from_slice(br#""}"#);
    let (length, sha256) = frame_line(&head, weaver_types::SCHEMA_FILE_BOUND as u64)?;
    let rest = &line[at + FORM.len()..];
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let (number, rest) = rest.split_at(digits);
    if number.is_empty() || number[0] == b'0' || number.len() > 19 {
        return None;
    }
    let version: u64 = std::str::from_utf8(number).ok()?.parse().ok()?;
    if !weaver_types::schema_version_admitted(version) {
        return None;
    }
    let quoted = rest.strip_prefix(br#","origin":"#)?.strip_suffix(b"}")?;
    let (quoted, routes_required) = match quoted.strip_suffix(br#","routes":"required""#) {
        Some(quoted) => (quoted, true),
        None => (quoted, false),
    };
    let origin: String = serde_json::from_slice(quoted).ok()?;
    if !weaver_types::origin_admitted(&origin)
        || serde_json::to_vec(&origin).ok()?.as_slice() != quoted
    {
        return None;
    }
    Some((
        length,
        sha256,
        SchemaFrameSaid {
            version,
            origin,
            routes_required,
        },
    ))
}

/// **What `lay-schema`'s frame line says beside its count and digest**: the
/// `version` and `origin` the declaration's key carries, and whether the
/// line asks that the schema declare `routes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SchemaFrameSaid {
    pub version: u64,
    pub origin: String,
    pub routes_required: bool,
}

/// **`lay-schema`'s frame**, read as [`read_frame_within`] reads one, with
/// what its line says (`weaver-admin-Spec` section 4, the schema, laid,
/// step 1).
pub(crate) fn read_schema_frame(
    input: impl std::io::Read,
) -> Result<(Frame, SchemaFrameSaid), FrameFault> {
    read_frame_judged(input, |line| {
        schema_frame_line(line).ok_or(FrameFault::Frame)
    })
}

/// The frame read with its line judged by `judge`, which names the count,
/// the digest and what else the line said, or the cause it refuses.
fn read_frame_judged<T, E: From<FrameFault>>(
    input: impl std::io::Read,
    judge: impl Fn(&[u8]) -> Result<(u64, String, T), E>,
) -> Result<(Frame, T), E> {
    // A buffer of one byte, so the line is read a byte at a time and the
    // count's read goes straight to the input: nothing past the one byte the
    // Spec allows is taken from the descriptor.
    let mut reader = std::io::BufReader::with_capacity(1, input);
    let mut line = Vec::new();
    (&mut reader)
        .take(FRAME_LINE_BOUND)
        .read_until(b'\n', &mut line)
        .map_err(|_| FrameFault::Frame)?;
    let Some(line) = line.strip_suffix(b"\n") else {
        return Err(FrameFault::Frame.into());
    };
    let (length, sha256, said) = judge(line)?;
    let mut bytes = Vec::new();
    (&mut reader)
        .take(length + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FrameFault::Frame)?;
    if bytes.len() as u64 != length {
        return Err(FrameFault::Frame.into());
    }
    if hex_digest(&bytes) != sha256 {
        return Err(FrameFault::Digest.into());
    }
    if std::str::from_utf8(&bytes).is_err() || bytes.contains(&0) {
        return Err(FrameFault::Encoding.into());
    }
    Ok((Frame { sha256, bytes }, said))
}

/// **Why an install did not answer installed**, whether the old wire file
/// was already replaced, so the outcome's record names what stands, and
/// whether the refusal was a ninth name, which answers `LoopRefused` naming
/// `count` rather than `BoundaryUnverified`.
#[derive(Debug)]
pub(crate) struct NotInstalled {
    pub why: String,
    pub laid: bool,
    pub count: bool,
}

/// **The install**, per `weaver-admin-Spec` section 4, steps 2 to 4, under
/// the invocation lock its caller holds: the agent's folder judged and never
/// made, `loop/` made where it does not stand and judged, the laid loops
/// listed and a ninth name refused, the cap file then the wire file each
/// written, set, synced and renamed over that name's own, the folder synced,
/// then this module's judge of that loop again, whose read must carry the
/// frame's digest and the line's cap.
pub(crate) fn install(
    folder: &Path,
    owner: u32,
    group: u32,
    frame: &Frame,
    named: &Named,
) -> Result<(), NotInstalled> {
    install_with(folder, owner, group, frame, named, |_| {}, || {}, || {})
}

/// [`install`], with `made` run on a `loop/` this install made once it is
/// shaped, `capped` run once the cap file is renamed and before the wire
/// file is written, and `between` run after the wire file's rename and
/// before the second judge, which tests use to disturb what was made or
/// laid.
#[allow(clippy::too_many_arguments)]
fn install_with(
    folder: &Path,
    owner: u32,
    group: u32,
    frame: &Frame,
    named: &Named,
    made: impl FnOnce(&Path),
    capped: impl FnOnce(),
    between: impl FnOnce(),
) -> Result<(), NotInstalled> {
    let before = |why: String| NotInstalled {
        why,
        laid: false,
        count: false,
    };
    let Some(agent) = open_agent_folder(folder, owner).map_err(before)? else {
        return Err(before(format!(
            "the agent's folder {} does not stand, and an install never makes it",
            folder.display()
        )));
    };
    let loop_path = folder.join(LOOP_FOLDER);
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    let (held, made_here) = match open_loop_folder(&agent, &loop_path) {
        Ok(Some(fd)) => (fd, false),
        Ok(None) => {
            nix::sys::stat::mkdirat(
                agent.as_fd(),
                LOOP_FOLDER,
                nix::sys::stat::Mode::from_bits_truncate(0o700),
            )
            .map_err(|e| before(said(&format!("cannot be made ({e})"))))?;
            match shape_made_folder(&agent, owner, group) {
                Ok(fd) => {
                    made(&loop_path);
                    (fd, true)
                }
                Err(why) => {
                    remove_made_folder(&agent);
                    return Err(before(said(&why)));
                }
            }
        }
        Err(why) => return Err(before(why)),
    };
    // **A refusal before the wire file's rename leaves the agent's folder as
    // it stood** (Spec section 4): the cap put back, and a `loop/` this
    // install made removed, so a folder left `root:root 0700` or empty never
    // refuses a later install, load or read.
    let outcome = lay(
        held, folder, &loop_path, owner, group, frame, named, capped, between,
    );
    if made_here && matches!(&outcome, Err(refused) if !refused.laid) {
        remove_made_folder(&agent);
    }
    outcome
}

/// `loop/` made closed by the install, given its owner, group and mode
/// through its own descriptor, so it never stands open to another
/// principal.
fn shape_made_folder(agent: &OwnedFd, owner: u32, group: u32) -> Result<OwnedFd, String> {
    let made = nix::fcntl::openat(
        agent.as_fd(),
        LOOP_FOLDER,
        DIRECTORY,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|e| format!("does not open once made ({e})"))?;
    std::os::unix::fs::fchown(&made, Some(owner), Some(group))
        .map_err(|e| format!("cannot be given its owner ({e})"))?;
    std::fs::File::from(
        made.try_clone()
            .map_err(|e| format!("does not open ({e})"))?,
    )
    .set_permissions(std::fs::Permissions::from_mode(LOOP_FOLDER_MODE))
    .map_err(|e| format!("cannot be given its mode ({e})"))?;
    Ok(made)
}

/// The `loop/` an install made, removed through the agent's descriptor. A
/// failure is said on standard error and leaves it, which the next judge
/// refuses by name.
fn remove_made_folder(agent: &OwnedFd) {
    if let Err(e) = nix::unistd::unlinkat(
        agent.as_fd(),
        LOOP_FOLDER,
        nix::unistd::UnlinkatFlags::RemoveDir,
    ) {
        eprintln!("weaver-admin: the loop folder this install made was not removed ({e})");
    }
}

/// The install from the loop folder's judge on: the folder judged, the laid
/// loops listed, the cap file and then the wire file laid, the folder
/// synced, `between`, and the judge of that loop again.
#[allow(clippy::too_many_arguments)]
fn lay(
    held: OwnedFd,
    folder: &Path,
    loop_path: &Path,
    owner: u32,
    group: u32,
    frame: &Frame,
    named: &Named,
    capped: impl FnOnce(),
    between: impl FnOnce(),
) -> Result<(), NotInstalled> {
    let before = |why: String| NotInstalled {
        why,
        laid: false,
        count: false,
    };
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    judge_loop_folder(&held, loop_path, owner, group).map_err(before)?;
    let laid_names = laid_names(&held, loop_path).map_err(before)?;
    // **A ninth name is refused before a byte is laid** (Spec section 4):
    // an install of a name already laid replaces that loop alone.
    if !laid_names.contains(&named.name) && laid_names.len() >= LOOPS_LAID {
        return Err(NotInstalled {
            why: said(&format!(
                "holds {LOOPS_LAID} loops, and {} is not among them",
                named.name
            )),
            laid: false,
            count: true,
        });
    }
    // The cap the name had, put back where the wire file is not laid.
    let old_cap = match read_cap(&held, loop_path, &named.name, owner, group) {
        Ok(cap) => cap,
        Err(why) if laid_names.contains(&named.name) => return Err(before(why)),
        Err(_) => None,
    };
    let cap = cap_file(&named.name);
    lay_file(
        &held,
        &cap,
        format!("{}\n", named.max_decodes).as_bytes(),
        owner,
        group,
    )
    .map_err(|why| before(said(&why)))?;
    capped();
    let wire = wire_file(&named.name);
    if let Err(why) = lay_file(&held, &wire, &frame.bytes, owner, group) {
        let restored = match old_cap {
            Some(old) => lay_file(&held, &cap, format!("{old}\n").as_bytes(), owner, group),
            None => nix::unistd::unlinkat(
                held.as_fd(),
                cap.as_str(),
                nix::unistd::UnlinkatFlags::NoRemoveDir,
            )
            .map_err(|e| format!("cannot remove {cap} ({e})")),
        };
        if let Err(also) = restored {
            eprintln!(
                "weaver-admin: the cap this install laid was not put back ({also}); the loop {} stands with the new cap",
                named.name
            );
        }
        return Err(before(said(&why)));
    }
    let after = |why: String| NotInstalled {
        why,
        laid: true,
        count: false,
    };
    std::fs::File::from(held)
        .sync_all()
        .map_err(|e| after(said(&format!("does not sync ({e})"))))?;
    between();
    match judge_named(folder, owner, group, &named.name) {
        Ok(Some(judged))
            if judged.election.sha256 == frame.sha256
                && judged.max_decodes == named.max_decodes =>
        {
            Ok(())
        }
        Ok(Some(_)) => Err(after(format!(
            "the loop {} read back does not carry the install's digest and cap",
            named.name
        ))),
        Ok(None) => Err(after(format!(
            "the loop {} does not stand after the install",
            named.name
        ))),
        Err(why) => Err(after(why)),
    }
}

/// **One file laid by a temporary file and a rename**, under the lock: a
/// stale temporary file removed first, the new one written root's, grouped
/// to the agent's group, mode 0640, its modification time set to now, synced
/// and renamed over `file`. A failure removes the temporary file and leaves
/// `file` as it stood.
fn lay_file(
    held: &OwnedFd,
    file: &str,
    bytes: &[u8],
    owner: u32,
    group: u32,
) -> Result<(), String> {
    let partial = partial_of(file);
    match nix::unistd::unlinkat(
        held.as_fd(),
        partial.as_str(),
        nix::unistd::UnlinkatFlags::NoRemoveDir,
    ) {
        Ok(()) | Err(Errno::ENOENT) => {}
        Err(e) => {
            return Err(format!(
                "holds a stale {partial} that cannot be removed ({e})"
            ));
        }
    }
    let unlink_partial = || {
        let _ = nix::unistd::unlinkat(
            held.as_fd(),
            partial.as_str(),
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        );
    };
    let written = (|| -> std::io::Result<()> {
        let fd = nix::fcntl::openat(
            held.as_fd(),
            partial.as_str(),
            OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            nix::sys::stat::Mode::from_bits_truncate(0o600),
        )?;
        let mut written = std::fs::File::from(fd);
        std::os::unix::fs::fchown(&written, Some(owner), Some(group))?;
        written.set_permissions(std::fs::Permissions::from_mode(WIRE_FILE_MODE))?;
        written.write_all(bytes)?;
        written.set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::now()))?;
        written.sync_all()
    })();
    if let Err(e) = written {
        unlink_partial();
        return Err(format!("cannot hold the new {file} ({e})"));
    }
    if let Err(e) = nix::fcntl::renameat(held.as_fd(), partial.as_str(), held.as_fd(), file) {
        unlink_partial();
        return Err(format!("cannot take the new {file} ({e})"));
    }
    Ok(())
}

/// The lowercase hex sha256 of `bytes`.
pub(crate) fn hex_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// **The agent's own folder**: the config base's parent joined with the
/// agent's name, `/etc/weaver/<agent>/` where the root is
/// `/etc/weaver/admin/<agent>`. `None` where the root has no grandparent.
pub(crate) fn agent_folder(root: &Path, agent: &str) -> Option<PathBuf> {
    root.parent()?.parent().map(|above| above.join(agent))
}

/// **The names laid in a judged `loop/`**, in name order: each `<name>.py`
/// whose name is under the grammar, which must stand beside its
/// `<name>.cap`, at most [`LOOPS_LAID`]. A cap with no wire file, an install
/// killed between its two renames, is no loop and is replaced by the next
/// install of its name; any other entry is not read. `wires.py`, the retired
/// layout's one wire file, is refused by name, and so is a wire file with no
/// cap.
fn laid_names(held: &OwnedFd, loop_path: &Path) -> Result<Vec<String>, String> {
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    let listed = (|| -> nix::Result<Vec<String>> {
        let mut dir = nix::dir::Dir::from_fd(nix::unistd::dup(held)?)?;
        let mut names = Vec::new();
        for entry in dir.iter() {
            if let Ok(name) = entry?.file_name().to_str() {
                names.push(name.to_string());
            }
        }
        Ok(names)
    })()
    .map_err(|e| said(&format!("does not list ({e})")))?;
    // **The retired layout's one wire file refuses by name**, whatever stands
    // beside it: `wires` is no loop's name, so the listing below never reads
    // it, and `update-stack.sh` moves it to `default.py` before its validate.
    if listed.iter().any(|entry| entry == RETIRED_WIRE_FILE) {
        return Err(said(&format!(
            "holds {RETIRED_WIRE_FILE}, the retired layout's one wire file, which update-stack.sh moves to default.py beside a cap of 8"
        )));
    }
    let mut wires: Vec<String> = listed
        .iter()
        .filter_map(|entry| entry.strip_suffix(WIRE_SUFFIX))
        .filter(|name| name_admitted(name))
        .map(str::to_string)
        .collect();
    wires.sort();
    for name in &wires {
        if !listed.contains(&cap_file(name)) {
            return Err(said(&format!(
                "holds {} with no {}",
                wire_file(name),
                cap_file(name)
            )));
        }
    }
    if wires.len() > LOOPS_LAID {
        return Err(said(&format!("holds more than {LOOPS_LAID} loops")));
    }
    Ok(wires)
}

/// **The judgment of every laid loop**: `Ok(None)` where the agent's folder
/// or the loop folder does not stand, every laid loop judged and read, in
/// name order, where both stand in their shape, and the reason otherwise.
/// `owner` is the uid every piece must belong to (root under a real
/// invocation), `group` the agent's own group, which the loop folder and
/// each file are grouped to.
pub(crate) fn judge_laid(
    folder: &Path,
    owner: u32,
    group: u32,
) -> Result<Option<Vec<Judged>>, String> {
    let Some((held, loop_path)) = open_judged(folder, owner, group)? else {
        return Ok(None);
    };
    let mut judged = Vec::new();
    for name in laid_names(&held, &loop_path)? {
        match judge_in(&held, &loop_path, &name, owner, group, &mut || {})? {
            Some(one) => judged.push(one),
            None => {
                return Err(format!(
                    "the loop {name} was listed and does not stand in {}",
                    loop_path.display()
                ));
            }
        }
    }
    Ok(Some(judged))
}

/// **The judgment of one loop by name**, which `read-loop` answers and the
/// install reads back: `Ok(None)` where the agent's folder or `loop/` does
/// not stand or no loop of that name is laid, the loop judged and read where
/// it is, and the reason otherwise. The laid loops are listed first, as the
/// load lists them, so a read tells why a load would refuse.
pub(crate) fn judge_named(
    folder: &Path,
    owner: u32,
    group: u32,
    name: &str,
) -> Result<Option<Judged>, String> {
    judge_named_with(folder, owner, group, name, || {})
}

/// [`judge_named`], with `opened` run between the wire file's open and its
/// look, which tests use to rename another file over it there.
fn judge_named_with(
    folder: &Path,
    owner: u32,
    group: u32,
    name: &str,
    mut opened: impl FnMut(),
) -> Result<Option<Judged>, String> {
    let Some((held, loop_path)) = open_judged(folder, owner, group)? else {
        return Ok(None);
    };
    if !laid_names(&held, &loop_path)?
        .iter()
        .any(|laid| laid == name)
    {
        return Ok(None);
    }
    judge_in(&held, &loop_path, name, owner, group, &mut opened)
}

/// **The removal**, per `weaver-admin-Spec` section 4, `remove-loop`, under
/// the invocation lock its caller holds: the agent's folder and `loop/`
/// opened and judged as the load judges them, the laid names listed as the
/// load lists them, the named loop judged, then its wire file and its cap
/// unlinked, the wire file first, so a removal killed between the two
/// leaves a stray cap, which is no loop, and the folder synced. `Ok(None)`
/// where either folder does not stand or the name is not laid; the removed
/// wire file's sha256 and byte count otherwise, for the act's `admin.log`
/// line.
pub(crate) fn remove(
    folder: &Path,
    owner: u32,
    group: u32,
    name: &str,
) -> Result<Option<(String, u64)>, String> {
    let Some((held, loop_path)) = open_judged(folder, owner, group)? else {
        return Ok(None);
    };
    if !laid_names(&held, &loop_path)?
        .iter()
        .any(|laid| laid == name)
    {
        return Ok(None);
    }
    let Some(judged) = judge_in(&held, &loop_path, name, owner, group, &mut || {})? else {
        return Ok(None);
    };
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    for file in [wire_file(name), cap_file(name)] {
        nix::unistd::unlinkat(
            held.as_fd(),
            file.as_str(),
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        )
        .map_err(|e| said(&format!("could not remove {file} ({e})")))?;
    }
    std::fs::File::from(held)
        .sync_all()
        .map_err(|e| said(&format!("does not sync after the removal ({e})")))?;
    Ok(Some((judged.election.sha256, judged.bytes.len() as u64)))
}

/// The agent's folder and `loop/` opened and judged: `None` where either
/// does not stand.
fn open_judged(
    folder: &Path,
    owner: u32,
    group: u32,
) -> Result<Option<(OwnedFd, PathBuf)>, String> {
    let Some(agent) = open_agent_folder(folder, owner)? else {
        return Ok(None);
    };
    let loop_path = folder.join(LOOP_FOLDER);
    let Some(held) = open_loop_folder(&agent, &loop_path)? else {
        return Ok(None);
    };
    judge_loop_folder(&held, &loop_path, owner, group)?;
    Ok(Some((held, loop_path)))
}

/// **One laid loop read through the judged `loop/`**: its wire file, then its
/// cap.
///
/// **A read that loses the race with an install's rename is read again,
/// once.** `read-loop` takes no lock (Spec section 4), so an install may
/// rename a new file over one this read has open, which then stands at link
/// count 0: the read judged nothing that stands. The second read opens what
/// the rename laid. A second loss is refused, as the first was before. A
/// rename that lands after the look leaves the read answering the file that
/// stood at its look, as any read made a moment before an install does.
fn judge_in(
    held: &OwnedFd,
    loop_path: &Path,
    name: &str,
    owner: u32,
    group: u32,
    opened: &mut dyn FnMut(),
) -> Result<Option<Judged>, String> {
    match judge_once(held, loop_path, name, owner, group, opened)? {
        Reading::Judged(judged) => Ok(judged),
        Reading::Replaced(_) => match judge_once(held, loop_path, name, owner, group, opened)? {
            Reading::Judged(judged) => Ok(judged),
            Reading::Replaced(why) => Err(why),
        },
    }
}

/// One read's outcome: judged, or a file replaced while it was open.
enum Reading {
    Judged(Option<Judged>),
    Replaced(String),
}

/// One file of a loop's read: its bytes and modification time, or replaced
/// while it was open.
enum FileRead {
    Read(Vec<u8>, i64),
    Replaced(String),
}

fn judge_once(
    held: &OwnedFd,
    loop_path: &Path,
    name: &str,
    owner: u32,
    group: u32,
    opened: &mut dyn FnMut(),
) -> Result<Reading, String> {
    let wire = wire_file(name);
    let wire_path = loop_path.join(&wire);
    let (bytes, modified) = match read_judged(
        held,
        &wire_path,
        &wire,
        WIRE_FILE_BOUND,
        owner,
        group,
        opened,
    )? {
        FileRead::Read(bytes, modified) => (bytes, modified),
        FileRead::Replaced(why) => return Ok(Reading::Replaced(why)),
    };
    let said = |what: &str| format!("the wire file {} {what}", wire_path.display());
    // **An empty file is no loop the frame can carry** (operator contract
    // section 8.9, 1 to 262144 bytes): refused, never answered laid.
    if bytes.is_empty() {
        return Err(said("is empty"));
    }
    let max_decodes = match read_cap_once(held, loop_path, name, owner, group)? {
        FileRead::Read(cap, _) => parse_cap(&cap).ok_or_else(|| {
            format!(
                "the cap file {} holds no decode cap from 1 to 63 and a newline",
                loop_path.join(cap_file(name)).display()
            )
        })?,
        FileRead::Replaced(why) => return Ok(Reading::Replaced(why)),
    };
    let file = wire_path
        .to_str()
        .ok_or_else(|| said("is not named in UTF-8"))?
        .to_owned();
    let sha256 = hex_digest(&bytes);
    Ok(Reading::Judged(Some(Judged {
        name: name.to_string(),
        election: WiresElection { file, sha256 },
        bytes,
        modified,
        max_decodes,
    })))
}

/// A cap file's bytes: the decimal cap from 1 to 63 with no leading zero,
/// then one newline, and nothing else.
fn parse_cap(bytes: &[u8]) -> Option<u8> {
    let digits = bytes.strip_suffix(b"\n")?;
    if digits.is_empty() || digits[0] == b'0' || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let cap: u64 = std::str::from_utf8(digits).ok()?.parse().ok()?;
    decodes_admitted(cap).then(|| u8::try_from(cap).ok())?
}

/// One read of a loop's cap file, judged as its wire file is.
fn read_cap_once(
    held: &OwnedFd,
    loop_path: &Path,
    name: &str,
    owner: u32,
    group: u32,
) -> Result<FileRead, String> {
    let cap = cap_file(name);
    read_judged(
        held,
        &loop_path.join(&cap),
        &cap,
        CAP_FILE_BOUND,
        owner,
        group,
        &mut || {},
    )
}

/// **The cap a loop holds now**, for the install to put back: `None` where
/// no cap file stands, the cap where one stands in its shape, and the reason
/// otherwise.
fn read_cap(
    held: &OwnedFd,
    loop_path: &Path,
    name: &str,
    owner: u32,
    group: u32,
) -> Result<Option<u8>, String> {
    match nix::sys::stat::fstatat(
        held.as_fd(),
        cap_file(name).as_str(),
        nix::fcntl::AtFlags::AT_SYMLINK_NOFOLLOW,
    ) {
        Err(Errno::ENOENT) => return Ok(None),
        Err(e) => {
            return Err(format!(
                "the cap file {} does not stat ({e})",
                loop_path.join(cap_file(name)).display()
            ));
        }
        Ok(_) => {}
    }
    match read_cap_once(held, loop_path, name, owner, group)? {
        FileRead::Read(bytes, _) => parse_cap(&bytes).map(Some).ok_or_else(|| {
            format!(
                "the cap file {} holds no decode cap from 1 to 63 and a newline",
                loop_path.join(cap_file(name)).display()
            )
        }),
        FileRead::Replaced(why) => Err(why),
    }
}

/// **One file of the loop folder, opened through its judged descriptor and
/// judged on its own**: a regular file, `owner`'s, grouped to the agent's
/// group, mode 0640, one link, at most `bound` bytes, no access entry, read
/// once through the judged descriptor at most one byte past the bound.
fn read_judged(
    held: &OwnedFd,
    path: &Path,
    file: &str,
    bound: u64,
    owner: u32,
    group: u32,
    opened: &mut dyn FnMut(),
) -> Result<FileRead, String> {
    let kind = if file.ends_with(CAP_SUFFIX) {
        "cap file"
    } else {
        "wire file"
    };
    let said = |what: &str| format!("the {kind} {} {what}", path.display());
    let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC;
    let fd = match nix::fcntl::openat(held.as_fd(), file, flags, nix::sys::stat::Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::ENOENT) => return Err(said("does not stand in the loop folder")),
        Err(Errno::ELOOP) => return Err(said("is a link")),
        Err(e) => return Err(said(&format!("does not open ({e})"))),
    };
    opened();
    let metadata = stat(&fd).map_err(|e| said(&format!("does not stat ({e})")))?;
    if !metadata.is_file() {
        return Err(said("is not a regular file"));
    }
    if metadata.uid() != owner {
        return Err(said("is not root's"));
    }
    if metadata.gid() != group {
        return Err(said("is not grouped to the agent's group"));
    }
    if metadata.mode() & 0o7777 != WIRE_FILE_MODE {
        return Err(said("is not mode 0640"));
    }
    if metadata.nlink() == 0 {
        return Ok(FileRead::Replaced(said("was replaced while it was read")));
    }
    if metadata.nlink() != 1 {
        return Err(said("has a link count other than 1"));
    }
    let past = || said(&format!("holds more than {bound} bytes"));
    if metadata.len() > bound {
        return Err(past());
    }
    no_access_entries(&fd).map_err(|why| said(&why))?;
    // **Read once, through the judged descriptor**, at most one byte past
    // the bound, so a file grown after the look is refused rather than
    // digested in part.
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(bound + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| said(&format!("does not read ({e})")))?;
    if bytes.len() as u64 > bound {
        return Err(past());
    }
    Ok(FileRead::Read(bytes, metadata.mtime()))
}

/// How every folder of the loop's is opened: never through a link.
const DIRECTORY: OFlag = OFlag::O_RDONLY
    .union(OFlag::O_DIRECTORY)
    .union(OFlag::O_NOFOLLOW)
    .union(OFlag::O_CLOEXEC);

/// **The agent's folder, opened and judged**, the one judge the load, the
/// install and the read share (Spec section 4's table): `None` where it does
/// not stand, its descriptor where it is a directory, `owner`'s, written by no
/// group and no other, with no access entry, and the reason otherwise.
pub(crate) fn open_agent_folder(folder: &Path, owner: u32) -> Result<Option<OwnedFd>, String> {
    let said = |what: &str| format!("the agent's folder {} {what}", folder.display());
    let agent = match nix::fcntl::open(folder, DIRECTORY, nix::sys::stat::Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::ENOENT) => return Ok(None),
        Err(Errno::ELOOP) => return Err(said("is a link")),
        Err(Errno::ENOTDIR) => return Err(said("is not a directory")),
        Err(e) => return Err(said(&format!("does not open ({e})"))),
    };
    let metadata = stat(&agent).map_err(|e| said(&format!("does not stat ({e})")))?;
    if metadata.uid() != owner {
        return Err(said("is not root's"));
    }
    if metadata.mode() & 0o022 != 0 {
        return Err(said("is writable by its group or by others"));
    }
    no_access_entries(&agent).map_err(|why| said(&why))?;
    Ok(Some(agent))
}

/// **`loop/` opened through the judged agent's folder**, never through a
/// link: `None` where it does not stand.
pub(crate) fn open_loop_folder(
    agent: &OwnedFd,
    loop_path: &Path,
) -> Result<Option<OwnedFd>, String> {
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    match nix::fcntl::openat(
        agent.as_fd(),
        LOOP_FOLDER,
        DIRECTORY,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => Ok(Some(fd)),
        Err(Errno::ENOENT) => Ok(None),
        Err(Errno::ELOOP) => Err(said("is a link")),
        Err(Errno::ENOTDIR) => Err(said("is not a directory")),
        Err(e) => Err(said(&format!("does not open ({e})"))),
    }
}

/// **`loop/` judged on its descriptor**: `owner`'s, grouped to the agent's
/// group, mode 0750, no access entry.
fn judge_loop_folder(
    held: &OwnedFd,
    loop_path: &Path,
    owner: u32,
    group: u32,
) -> Result<(), String> {
    let said = |what: &str| format!("the loop folder {} {what}", loop_path.display());
    let metadata = stat(held).map_err(|e| said(&format!("does not stat ({e})")))?;
    if metadata.uid() != owner {
        return Err(said("is not root's"));
    }
    if metadata.gid() != group {
        return Err(said("is not grouped to the agent's group"));
    }
    if metadata.mode() & 0o7777 != LOOP_FOLDER_MODE {
        return Err(said("is not mode 0750"));
    }
    no_access_entries(held).map_err(|why| said(&why))
}

/// **Whether a loop stands to read**, the agent's folder judged first as the
/// load judges it (Spec section 4): `false` where the agent's folder or
/// `loop/` does not stand, and the agent's folder's refusal where it is out
/// of its shape.
pub(crate) fn loop_stands(folder: &Path, owner: u32) -> Result<bool, String> {
    let Some(agent) = open_agent_folder(folder, owner)? else {
        return Ok(false);
    };
    Ok(open_loop_folder(&agent, &folder.join(LOOP_FOLDER))?.is_some())
}

fn stat(fd: &OwnedFd) -> std::io::Result<std::fs::Metadata> {
    std::fs::File::from(fd.try_clone()?).metadata()
}

fn no_access_entries(fd: &OwnedFd) -> Result<(), String> {
    match crate::carries_access_entries_fd(fd.as_fd()) {
        Ok(false) => Ok(()),
        Ok(true) => Err("carries an access-control entry beyond its mode".into()),
        Err(e) => Err(format!(
            "has access-control entries that cannot be read ({e})"
        )),
    }
}

#[cfg(test)]
mod tests;
