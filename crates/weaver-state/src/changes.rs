//! The changes file and its one writer, per `weaver-state-Spec` section 3.1:
//! each change that landed in memory is added to one file in the member's
//! room, so that it reaches the drive while the agent runs.
//!
//! A change is an opaque string of bytes. Nothing here knows SQL, the tee's
//! grammar or a turn: what may join, and where a load stops, are the
//! caller's.
//!
//! All integers are little-endian. The header is 113 bytes. Its first 73 never
//! change: the magic with the format's version as its last byte, a flag saying
//! whether the file follows a save point, that save point's SHA-256 (zeros
//! where it follows none), and the SHA-256 of the bytes before. The mark comes
//! after them: a u64, the offset up to which the drive has confirmed the file,
//! and its SHA-256. Each entry is the change's length as a u32, the SHA-256
//! over those four bytes and the change, and the change.
//!
//! **The mark tells a loss from damage.** It is written after each sync, so
//! what stands before it was on the drive whole. A bad entry there is damage. A
//! bad entry past it was in a batch the drive never confirmed, whatever a power
//! cut left of that batch, and is a torn end.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::OFlag;
use nix::sys::stat::Mode;
use sha2::Digest;

mod keeping;

pub use keeping::{Keeping, Landed, Wanted};

/// **The longest change the file holds.** A change is the line the tee
/// brought, so this is the largest frame the member reads from the tee:
/// `LineReader::FRAME_BOUND` in the member's binary, which the library
/// cannot name.
pub const MAX_CHANGE_BYTES: usize = 8 * 1024 * 1024;

/// **How much may wait for the drive**, per `weaver-state-Spec` section 3.1:
/// past it the writer stops for the run. The count is of the entries, as the
/// file holds them, that are not yet synced.
pub const WAITING_BOUND: u64 = 64 * 1024 * 1024;

/// The header's length, which is also where a file with no entry ends.
pub const HEADER_BYTES: u64 = MARK_AT + 40;

/// Where the mark stands, inside the drive's first sector, which a drive
/// writes whole.
const MARK_AT: u64 = 73;

/// What a file's name begins with while it is being made.
const MADE: &str = ".new-";

const MAGIC: [u8; 8] = *b"WVCHG\0\0\x01";

/// An entry's length and checksum, ahead of its change.
const ENTRY_HEAD_BYTES: usize = 4 + 32;

/// The save point a changes file follows, by that save point's SHA-256, or
/// none where the run began with no save point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Follows {
    None,
    SavePoint([u8; 32]),
}

/// Why a changes file is not begun, resumed, read or removed, in plain
/// words and with the file's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangesFault {
    name: String,
    why: String,
}

impl ChangesFault {
    fn new(name: &str, why: impl Into<String>) -> Self {
        Self {
            name: name.to_string(),
            why: why.into(),
        }
    }
}

impl std::fmt::Display for ChangesFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "changes file {}: {}", self.name, self.why)
    }
}

/// What became of a queued change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queued {
    /// It waits for the writer.
    Joined,
    /// The writer has stopped for this run and did not take it.
    Stopped,
}

/// How far behind the drive is, per `weaver-state-Spec` section 3.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behind {
    /// The bytes of the entries not yet synced.
    pub bytes: u64,
    /// How many entries those are.
    pub changes: u64,
    /// How long the oldest of them has waited.
    pub oldest: Option<Duration>,
    /// Why the writer stopped, where it has.
    pub stopped: Option<String>,
}

/// The file behind the writer. It is a trait so that a test can stand a slow
/// or a failing drive in its place.
trait Drive: Send + 'static {
    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()>;
    fn sync(&mut self) -> std::io::Result<()>;
    /// Write the mark: the drive has confirmed the file up to `at`.
    fn mark(&mut self, at: u64) -> std::io::Result<()>;
}

impl Drive for File {
    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        Write::write_all(self, bytes)
    }

    fn sync(&mut self) -> std::io::Result<()> {
        self.sync_data()
    }

    fn mark(&mut self, at: u64) -> std::io::Result<()> {
        self.write_all_at(&mark(at), MARK_AT)
    }
}

struct Waiting {
    change: Vec<u8>,
    since: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Closing {
    Open,
    /// Write what waits, then end.
    Finish,
    /// End after the batch in hand.
    Abandon,
}

struct State {
    queue: VecDeque<Waiting>,
    /// Bytes and count of every entry not yet synced, the batch in hand
    /// included.
    bytes: u64,
    changes: u64,
    /// When the oldest entry of the batch in hand joined.
    in_hand: Option<Instant>,
    stopped: Option<String>,
    closing: Closing,
}

impl State {
    /// Stop for the run and drop what waits. The first reason is the one
    /// kept. The batch in hand stays counted until the writer is done with
    /// it.
    fn stop(&mut self, why: String) {
        for waiting in self.queue.drain(..) {
            self.bytes -= entry_bytes(&waiting.change);
            self.changes -= 1;
        }
        self.stopped.get_or_insert(why);
    }
}

struct Shared {
    /// Never held across a write or a sync, since nothing in the agent waits
    /// for the writer.
    state: Mutex<State>,
    /// The writer waits here for a change or a close.
    work: Condvar,
    /// A drain waits here for a batch to end.
    idle: Condvar,
}

const POISONED: &str = "the writer's queue was left broken by a failure";

/// The one writer of a changes file: a queue, and a named thread that owns
/// the file.
pub struct ChangesWriter {
    name: String,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl ChangesWriter {
    /// Create the file, never over another, write its header and sync the
    /// file and the room, so that the file stands before a change joins it.
    /// **It is made under a name of its own and then given the finished one**,
    /// so a power cut leaves no file with half a header.
    pub fn begin(
        room: BorrowedFd<'_>,
        name: &str,
        follows: Follows,
    ) -> Result<ChangesWriter, ChangesFault> {
        Self::begin_through(room, name, follows, |file| file)
    }

    /// [`ChangesWriter::begin`] on the writer's own thread: the changes queue
    /// at once, and the first thing the thread does is to make the file. One
    /// that cannot be made stops the writer, which says why.
    fn begin_behind(
        room: OwnedFd,
        name: &str,
        follows: Follows,
    ) -> Result<ChangesWriter, ChangesFault> {
        let theirs = name.to_string();
        Self::stand(name, move |shared| {
            match make(room.as_fd(), &theirs, follows) {
                Ok(file) => write_out(shared, file, &theirs, HEADER_BYTES),
                Err(fault) => {
                    if let Ok(mut state) = shared.state.lock() {
                        state.stop(fault.to_string());
                    }
                    shared.idle.notify_all();
                }
            }
        })
    }

    fn begin_through<D: Drive>(
        room: BorrowedFd<'_>,
        name: &str,
        follows: Follows,
        drive: impl FnOnce(File) -> D,
    ) -> Result<ChangesWriter, ChangesFault> {
        let file = make(room, name, follows)?;
        let started = Self::start(name, drive(file), HEADER_BYTES);
        if started.is_err() {
            let _ = remove(room, name);
        }
        started
    }

    /// Open a file that stands, cut it at `at` and go on adding there, so
    /// that nothing past the cut is ever read again. `at` is a place the
    /// reader gave: [`HEADER_BYTES`] or a [`Change::ends_at`].
    pub fn resume(
        room: BorrowedFd<'_>,
        name: &str,
        at: u64,
    ) -> Result<ChangesWriter, ChangesFault> {
        let (mut file, length) = open_regular(room, name, OFlag::O_WRONLY)?
            .ok_or_else(|| ChangesFault::new(name, "no such file"))?;
        // A cut past the end would leave a hole of zeros.
        if at < HEADER_BYTES || at > length {
            return Err(ChangesFault::new(
                name,
                format!("cannot be cut at {at}: it holds {length} bytes"),
            ));
        }
        let sync = |file: &File| {
            file.sync_all()
                .map_err(|e| ChangesFault::new(name, format!("sync: {e}")))
        };
        // The mark is true at every step a power cut could stop at: what it
        // covers is synced before it, and it is lowered before the cut.
        sync(&file)?;
        file.write_all_at(&mark(at), MARK_AT)
            .map_err(|e| ChangesFault::new(name, format!("write mark: {e}")))?;
        sync(&file)?;
        file.set_len(at)
            .map_err(|e| ChangesFault::new(name, format!("cut: {e}")))?;
        sync(&file)?;
        file.seek(SeekFrom::Start(at))
            .map_err(|e| ChangesFault::new(name, format!("seek: {e}")))?;
        Self::start(name, file, at)
    }

    fn start(name: &str, drive: impl Drive, at: u64) -> Result<ChangesWriter, ChangesFault> {
        let file_name = name.to_string();
        Self::stand(name, move |shared| write_out(shared, drive, &file_name, at))
    }

    /// The queue, and the thread that empties it.
    fn stand(
        name: &str,
        writes: impl FnOnce(&Shared) + Send + 'static,
    ) -> Result<ChangesWriter, ChangesFault> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                bytes: 0,
                changes: 0,
                in_hand: None,
                stopped: None,
                closing: Closing::Open,
            }),
            work: Condvar::new(),
            idle: Condvar::new(),
        });
        let theirs = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("state-changes".into())
            .spawn(move || writes(&theirs))
            .map_err(|e| ChangesFault::new(name, format!("start the writer: {e}")))?;
        Ok(ChangesWriter {
            name: name.to_string(),
            shared,
            thread: Some(thread),
        })
    }

    /// Hand one change to the writer. This never waits for the drive. A
    /// change the file cannot hold, empty or past [`MAX_CHANGE_BYTES`],
    /// stops the writer, since going on without it would leave a hole.
    pub fn queue(&self, change: Vec<u8>) -> Queued {
        let Ok(mut state) = self.shared.state.lock() else {
            return Queued::Stopped;
        };
        if state.stopped.is_some() {
            return Queued::Stopped;
        }
        let why = if change.is_empty() {
            Some("an empty change was queued".to_string())
        } else if change.len() > MAX_CHANGE_BYTES {
            Some(format!(
                "a change of {} bytes is past the bound of {MAX_CHANGE_BYTES}",
                change.len()
            ))
        } else if state.bytes + entry_bytes(&change) > WAITING_BOUND {
            Some(format!("more than {WAITING_BOUND} bytes would wait"))
        } else {
            None
        };
        let queued = match why {
            Some(why) => {
                state.stop(ChangesFault::new(&self.name, why).to_string());
                Queued::Stopped
            }
            None => {
                state.bytes += entry_bytes(&change);
                state.changes += 1;
                state.queue.push_back(Waiting {
                    change,
                    since: Instant::now(),
                });
                Queued::Joined
            }
        };
        drop(state);
        self.shared.work.notify_one();
        if queued == Queued::Stopped {
            self.shared.idle.notify_all();
        }
        queued
    }

    /// How far behind the drive is, and whether the writer has stopped.
    pub fn behind(&self) -> Behind {
        let Ok(state) = self.shared.state.lock() else {
            return Behind {
                bytes: 0,
                changes: 0,
                oldest: None,
                stopped: Some(ChangesFault::new(&self.name, POISONED).to_string()),
            };
        };
        Behind {
            bytes: state.bytes,
            changes: state.changes,
            oldest: state
                .in_hand
                .or_else(|| state.queue.front().map(|waiting| waiting.since))
                .map(|since| since.elapsed()),
            stopped: state.stopped.clone(),
        }
    }

    /// Wait until nothing waits. False where the writer has stopped, or
    /// where changes still wait at the deadline.
    pub fn drain(&self, deadline: Instant) -> bool {
        let Ok(mut state) = self.shared.state.lock() else {
            return false;
        };
        loop {
            if state.stopped.is_some() {
                return false;
            }
            if state.changes == 0 {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = match self.shared.idle.wait_timeout(state, left) {
                Ok((state, _)) => state,
                Err(_) => return false,
            };
        }
    }

    /// Write what waits, end the thread and answer where the file was left.
    /// This waits on the drive for as long as the drive takes.
    pub fn finish(mut self) -> Behind {
        let failed = !self.close(Closing::Finish);
        let mut behind = self.behind();
        if failed {
            behind.stopped.get_or_insert_with(|| {
                ChangesFault::new(&self.name, "the writer thread failed").to_string()
            });
        }
        behind
    }

    /// Ask the thread to end and join it, so that no thread outlives its
    /// writer holding the file. False where the thread had failed.
    fn close(&mut self, closing: Closing) -> bool {
        let Some(thread) = self.thread.take() else {
            return true;
        };
        if let Ok(mut state) = self.shared.state.lock() {
            state.closing = closing;
        }
        self.shared.work.notify_one();
        thread.join().is_ok()
    }
}

impl Drop for ChangesWriter {
    /// What still waits is left unwritten: the file stays a whole prefix.
    fn drop(&mut self) {
        self.close(Closing::Abandon);
    }
}

/// Create the file, its header and its name on the drive.
fn make(room: BorrowedFd<'_>, name: &str, follows: Follows) -> Result<File, ChangesFault> {
    checked_name(name)?;
    let made = format!("{MADE}{name}");
    // What a begin that was cut off left behind. Most often nothing stands, and
    // then the room is not synced.
    match unlink(room, &made) {
        Ok(true) => sync_room(room, &made)?,
        Ok(false) => {}
        Err(fault) => return Err(fault),
    }
    let fd = nix::fcntl::openat(
        room,
        made.as_str(),
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::S_IRUSR | Mode::S_IWUSR,
    )
    .map_err(|e| ChangesFault::new(name, format!("create: {e}")))?;
    let mut file = File::from(fd);
    let outcome = (|| {
        Write::write_all(&mut file, &header(follows))
            .map_err(|e| ChangesFault::new(name, format!("write header: {e}")))?;
        #[cfg(test)]
        waits_for_the_drive();
        file.sync_all()
            .map_err(|e| ChangesFault::new(name, format!("sync: {e}")))?;
        // The link refuses a name that stands.
        nix::unistd::linkat(
            room,
            made.as_str(),
            room,
            name,
            nix::fcntl::AtFlags::empty(),
        )
        .map_err(|e| ChangesFault::new(name, format!("name: {e}")))?;
        // This removal syncs the room, the new name with it.
        let named = remove(room, &made);
        if named.is_err() {
            let _ = remove(room, name);
        }
        named
    })();
    if outcome.is_err() {
        let _ = remove(room, &made);
    }
    outcome.map(|()| file)
}

/// The writer thread: take all that waits, write it in one go, sync once,
/// and only then mark it and count it as no longer waiting. `at` is where the
/// file ends. The mark waits for no sync of its own: one that is lost leaves
/// the older one, which is still true.
fn write_out(shared: &Shared, mut drive: impl Drive, name: &str, mut at: u64) {
    loop {
        let batch = {
            let Ok(mut state) = shared.state.lock() else {
                return;
            };
            loop {
                if state.stopped.is_some() || state.closing == Closing::Abandon {
                    return;
                }
                if !state.queue.is_empty() {
                    break;
                }
                if state.closing == Closing::Finish {
                    return;
                }
                state = match shared.work.wait(state) {
                    Ok(state) => state,
                    Err(_) => return,
                };
            }
            state.in_hand = state.queue.front().map(|waiting| waiting.since);
            std::mem::take(&mut state.queue)
        };
        let changes = batch.len() as u64;
        let bytes: u64 = batch.iter().map(|w| entry_bytes(&w.change)).sum();
        let mut out = Vec::with_capacity(bytes as usize);
        // Each change is freed as it is copied.
        for waiting in batch {
            append_entry(&mut out, &waiting.change);
        }
        let outcome = drive
            .write_all(&out)
            .map_err(|e| format!("write: {e}"))
            .and_then(|()| drive.sync().map_err(|e| format!("sync: {e}")))
            .and_then(|()| {
                at += bytes;
                drive.mark(at).map_err(|e| format!("write mark: {e}"))
            });
        let Ok(mut state) = shared.state.lock() else {
            return;
        };
        state.bytes -= bytes;
        state.changes -= changes;
        state.in_hand = None;
        if let Err(why) = outcome {
            state.stop(ChangesFault::new(name, why).to_string());
        }
        drop(state);
        shared.idle.notify_all();
    }
}

fn entry_bytes(change: &[u8]) -> u64 {
    (ENTRY_HEAD_BYTES + change.len()) as u64
}

/// The caller bounds the change by [`MAX_CHANGE_BYTES`], so its length fits.
fn append_entry(out: &mut Vec<u8>, change: &[u8]) {
    let length = (change.len() as u32).to_le_bytes();
    out.extend_from_slice(&length);
    out.extend_from_slice(&entry_check(length, change));
    out.extend_from_slice(change);
}

fn entry_check(length: [u8; 4], change: &[u8]) -> [u8; 32] {
    let mut hasher = sha2::Sha256::new();
    hasher.update(length);
    hasher.update(change);
    hasher.finalize().into()
}

fn header(follows: Follows) -> Vec<u8> {
    let (flag, digest) = match follows {
        Follows::None => (0, [0; 32]),
        Follows::SavePoint(digest) => (1, digest),
    };
    let mut out = Vec::with_capacity(HEADER_BYTES as usize);
    out.extend_from_slice(&MAGIC);
    out.push(flag);
    out.extend_from_slice(&digest);
    let check = sha2::Sha256::digest(&out);
    out.extend_from_slice(&check);
    out.extend_from_slice(&mark(HEADER_BYTES));
    out
}

/// The mark's forty bytes: the offset and its check.
fn mark(at: u64) -> [u8; 40] {
    let mut out = [0; 40];
    out[..8].copy_from_slice(&at.to_le_bytes());
    let check = sha2::Sha256::digest(&out[..8]);
    out[8..].copy_from_slice(&check);
    out
}

/// A name is one entry of the room and can reach nothing outside it.
fn checked_name(name: &str) -> Result<(), ChangesFault> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(ChangesFault::new(name, "not a name in the room"));
    }
    Ok(())
}

/// Open a regular file that stands in the room, never through a link, and
/// answer it with its length. `None` where no such name stands.
fn open_regular(
    room: BorrowedFd<'_>,
    name: &str,
    access: OFlag,
) -> Result<Option<(File, u64)>, ChangesFault> {
    checked_name(name)?;
    // Non-blocking, so a pipe at the name is refused and never waited on.
    let flags = access | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC;
    let fd = match nix::fcntl::openat(room, name, flags, Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::ENOENT) => return Ok(None),
        Err(Errno::ELOOP) => return Err(ChangesFault::new(name, "is a symbolic link")),
        Err(e) => return Err(ChangesFault::new(name, format!("open: {e}"))),
    };
    let stat = nix::sys::stat::fstat(fd.as_fd())
        .map_err(|e| ChangesFault::new(name, format!("fstat: {e}")))?;
    if stat.st_mode & nix::libc::S_IFMT != nix::libc::S_IFREG {
        return Err(ChangesFault::new(name, "not a regular file"));
    }
    Ok(Some((File::from(fd), stat.st_size as u64)))
}

/// One change as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub bytes: Vec<u8>,
    /// The offset just past this entry, where [`ChangesWriter::resume`] may
    /// cut.
    pub ends_at: u64,
}

/// A changes file open for reading: its header judged, its entries read one
/// at a time.
#[derive(Debug)]
pub struct ChangesFile {
    pub follows: Follows,
    name: String,
    file: BufReader<File>,
    /// The offset of the next entry.
    at: u64,
    /// The file's length when it was opened.
    length: u64,
    /// The mark: the drive confirmed the file up to here.
    synced: u64,
    ended: bool,
    torn: bool,
    fault: Option<ChangesFault>,
}

/// Open the changes file of that name, or `None` where none stands.
pub fn read(room: BorrowedFd<'_>, name: &str) -> Result<Option<ChangesFile>, ChangesFault> {
    let Some((file, length)) = open_regular(room, name, OFlag::O_RDONLY)? else {
        return Ok(None);
    };
    let fault = |why: &str| Err(ChangesFault::new(name, why));
    if length < HEADER_BYTES {
        return fault("is shorter than its header");
    }
    let mut file = BufReader::new(file);
    let mut head = [0; HEADER_BYTES as usize];
    file.read_exact(&mut head)
        .map_err(|e| ChangesFault::new(name, format!("read header: {e}")))?;
    if head[..7] != MAGIC[..7] {
        return fault("is not a changes file");
    }
    if head[7] != MAGIC[7] {
        return fault("is of a version this build does not read");
    }
    if sha2::Sha256::digest(&head[..41]).as_slice() != &head[41..73] {
        return fault("the header fails its check");
    }
    let mut digest = [0; 32];
    digest.copy_from_slice(&head[9..41]);
    let follows = match head[8] {
        0 if digest == [0; 32] => Follows::None,
        1 => Follows::SavePoint(digest),
        _ => return fault("the header does not say what it follows"),
    };
    let mut synced = [0; 8];
    synced.copy_from_slice(&head[73..81]);
    let synced = u64::from_le_bytes(synced);
    if mark(synced) != head[73..] || synced < HEADER_BYTES {
        return fault("the mark of what the drive confirmed fails its check");
    }
    if synced > length {
        return fault("is shorter than what the drive had confirmed");
    }
    Ok(Some(ChangesFile {
        follows,
        name: name.to_string(),
        file,
        at: HEADER_BYTES,
        length,
        synced,
        ended: false,
        torn: false,
        fault: None,
    }))
}

impl ChangesFile {
    /// The next change in the order it was added, or `None` at the end. An
    /// entry past the mark that is short or fails its check is a torn end and
    /// ends the reading. Before the mark it is damage, and a fault, which
    /// every later call answers again.
    pub fn next_change(&mut self) -> Result<Option<Change>, ChangesFault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        if self.ended {
            return Ok(None);
        }
        let outcome = self.entry();
        match &outcome {
            Ok(Some(_)) => {}
            Ok(None) => self.ended = true,
            Err(fault) => self.fault = Some(fault.clone()),
        }
        outcome
    }

    /// Whether the reading ended at a torn end. It says so once
    /// [`ChangesFile::next_change`] has answered `None`.
    pub fn torn(&self) -> bool {
        self.torn
    }

    fn entry(&mut self) -> Result<Option<Change>, ChangesFault> {
        let left = self.length - self.at;
        if left == 0 {
            return Ok(None);
        }
        if left < ENTRY_HEAD_BYTES as u64 {
            return self.bad();
        }
        let mut length = [0; 4];
        let mut check = [0; 32];
        self.fill(&mut length)?;
        self.fill(&mut check)?;
        let claimed = u32::from_le_bytes(length) as usize;
        let ends_at = self.at + (ENTRY_HEAD_BYTES + claimed) as u64;
        // The length is judged before anything of its size is allocated.
        if claimed > 0 && claimed <= MAX_CHANGE_BYTES && ends_at <= self.length {
            let mut bytes = vec![0; claimed];
            self.fill(&mut bytes)?;
            if entry_check(length, &bytes) == check {
                self.at = ends_at;
                return Ok(Some(Change { bytes, ends_at }));
            }
        }
        self.bad()
    }

    /// The entry at `at` is short or fails its check: damage where the drive
    /// had confirmed it, and a torn end where it had not.
    fn bad(&mut self) -> Result<Option<Change>, ChangesFault> {
        if self.at < self.synced {
            return Err(ChangesFault::new(
                &self.name,
                format!("is damaged at byte {}", self.at),
            ));
        }
        self.torn = true;
        Ok(None)
    }

    /// Read bytes the file's length says it holds, so any failure, an early
    /// end included, is a fault and never an end.
    fn fill(&mut self, into: &mut [u8]) -> Result<(), ChangesFault> {
        self.file
            .read_exact(into)
            .map_err(|e| ChangesFault::new(&self.name, format!("read: {e}")))
    }
}

/// Remove the file and sync the room, so that it does not come back. **The room
/// is synced where the name does not stand too**: a removal whose sync failed is
/// tried again, and finds the name gone and not yet durably so.
pub fn remove(room: BorrowedFd<'_>, name: &str) -> Result<(), ChangesFault> {
    checked_name(name)?;
    unlink(room, name)?;
    sync_room(room, name)
}

/// Take the name away. Answers whether it stood.
fn unlink(room: BorrowedFd<'_>, name: &str) -> Result<bool, ChangesFault> {
    match nix::unistd::unlinkat(room, name, nix::unistd::UnlinkatFlags::NoRemoveDir) {
        Ok(()) => Ok(true),
        Err(Errno::ENOENT) => Ok(false),
        Err(e) => Err(ChangesFault::new(name, format!("remove: {e}"))),
    }
}

fn sync_room(room: BorrowedFd<'_>, name: &str) -> Result<(), ChangesFault> {
    #[cfg(test)]
    waits_for_the_drive();
    nix::unistd::fsync(room).map_err(|e| ChangesFault::new(name, format!("sync room: {e}")))
}

// The syncs of a file's making and removal on this thread, and how long each
// one is held, for the test that shows what waits on a slow drive.
// #118: a test-only hook, kept beside the production code it observes.
#[cfg(test)]
thread_local! {
    static SYNCS: std::cell::Cell<(usize, Duration)> =
        const { std::cell::Cell::new((0, Duration::ZERO)) };
}

#[cfg(test)]
fn waits_for_the_drive() {
    let (count, held) = SYNCS.get();
    SYNCS.set((count + 1, held));
    std::thread::sleep(held);
}

#[cfg(test)]
mod tests;
