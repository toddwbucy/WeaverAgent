//! conforms: web-the-box-takes-only-the-picks-files-from-the-console-and-renames-each-only-on-its-sha256
//!
//! **`admin-con setup pull`** (Spec 8.3): Weaver Web moves the model to the
//! appliance, and the appliance contacts no model source. admin-con asks
//! `describe` for the picks' files, then takes each file it lacks from the
//! console as a third setup ask, one file per connection, into the directory
//! `--into` names, in Hugging Face's layout:
//!
//! 1. `describe`: every pick `verified` and every file carrying its SHA-256,
//!    else `refused` `not_verified`; every path and blob checked before any
//!    byte.
//! 2. A blob that stands and hashes to its SHA-256 is found and not fetched;
//!    a partial is hashed again and resumed from its length.
//! 3. The free space is checked against the bytes left before any byte.
//! 4. One `pull` per file, from the partial's length.
//! 5. The bytes are written to `<blob>.incomplete`, opened without following
//!    a link, and hashed as they come. A cut or a stall is a setback, retried
//!    from the bytes written after `backoff` times the setbacks so far; the
//!    sixth fails the command. A console that answers `busy` is no setback:
//!    it is asked again after `busy_pause`, and the command fails once one
//!    file has waited `busy_limit` on it.
//! 6. Only a SHA-256 match renames the partial to its blob, and each of the
//!    blob's snapshot paths is linked to it. A mismatch removes the partial
//!    and fails the command.
//!
//! **One JSON line per file** on standard output, then one line for the
//! whole: `pulled` (0), `refused` (4), `unreachable` (3), `fault` (1) or
//! `usage` (2). The box never removes a file it did not write, never writes
//! outside `--into` and dials no host but the console its config names.
//!
//! **The steps are a library the transfer shares** (Spec 8.3,
//! `link::transfer_box`): [`plan`], [`found`], [`place_free`] and [`fetch`],
//! the transfer asking each file by its ticket ([`Source::Ticket`]),
//! reporting its bytes ([`Progress`]), remembering what it verified
//! ([`Verified`]) and setting the transfer's modes where its cache does
//! ([`Cache::with_modes`]): the partial made 0600 and set 0644 before its
//! rename, and a found blob of another mode set 0644.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use tokio::io::AsyncReadExt;

use crate::hugging_face::cache::{Cache, Hasher, hash_from_start};
use crate::hugging_face::repo::{RepoId, is_commit, is_repo_path};
use crate::link::box_line::{Printer, Status};
use crate::link::client::{ASK_SECS, Asked, Pulled, Trust};
use crate::link::dir_at::{Dir, Make, Standing};
use crate::link::frames::{
    Described, FromClient, Plane, Refusal, SetupAsk, ToClient, TransferProgress,
};
use crate::link::verified::Verified;

/// **Where each file is asked** (Spec 8.3): `setup pull`'s plain pull on
/// the setup connection, or the transfer's ticketed pull beside the live
/// admin connection.
#[derive(Debug, Clone)]
pub(crate) enum Source {
    Plain,
    Ticket(String),
}

impl Source {
    fn ask(&self, blob: &str, offset: u64) -> SetupAsk {
        match self {
            Source::Plain => SetupAsk::Pull {
                blob: blob.to_owned(),
                offset,
            },
            Source::Ticket(ticket) => SetupAsk::TicketedPull {
                ticket: ticket.clone(),
                blob: blob.to_owned(),
                offset,
            },
        }
    }
}

/// **A transfer's progress**, each blob's bytes and the bytes it holds,
/// read by the transfer's ticker and written by [`fetch`] after each write.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    files: std::sync::Mutex<(bool, BTreeMap<String, TransferProgress>)>,
}

impl Progress {
    /// A blob's bytes and what it holds now.
    pub(crate) fn set(&self, blob: &str, bytes: u64, done: u64) {
        let mut files = self.files.lock().unwrap();
        files.0 = true;
        files.1.insert(
            blob.to_owned(),
            TransferProgress {
                blob: blob.to_owned(),
                bytes,
                done,
            },
        );
    }

    /// **Changed again**, for a snapshot taken and not sent: the next take
    /// sends what the blobs hold then, a newer write's included.
    pub(crate) fn changed_again(&self) {
        self.files.lock().unwrap().0 = true;
    }

    /// Every blob's progress, where any changed since the last take.
    pub(crate) fn take_changed(&self) -> Option<Vec<TransferProgress>> {
        let mut files = self.files.lock().unwrap();
        if !files.0 {
            return None;
        }
        files.0 = false;
        Some(files.1.values().cloned().collect())
    }
}

/// **The pull's pace** (Spec 8.3): the bound on each ask's answer, the
/// longest wait for a byte before a stall, the backoff's step, the setbacks
/// a file may take before the command fails, and the wait on a busy console,
/// each ask's pause and the most one file waits.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    pub ask: Duration,
    pub stall: Duration,
    pub backoff: Duration,
    pub setbacks: u32,
    pub busy_pause: Duration,
    pub busy_limit: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            ask: Duration::from_secs(ASK_SECS),
            stall: Duration::from_secs(STALL_SECS),
            backoff: Duration::from_secs(BACKOFF_SECS),
            setbacks: SETBACKS,
            busy_pause: Duration::from_secs(BUSY_PAUSE_SECS),
            busy_limit: Duration::from_secs(BUSY_LIMIT_SECS),
        }
    }
}

/// A read that brings no byte within this is a stall, as a pull's read is
/// on the console (Spec 2.15).
pub const STALL_SECS: u64 = 60;
/// The backoff's step: a retry waits this times the setbacks so far.
pub const BACKOFF_SECS: u64 = 5;
/// The setback that fails the command.
pub const SETBACKS: u32 = 6;
/// A busy console is asked again after this.
pub const BUSY_PAUSE_SECS: u64 = 30;
/// The most one file waits on a busy console before the command fails.
pub const BUSY_LIMIT_SECS: u64 = 2 * 60 * 60;
/// The one buffer a file's bytes pass through.
const CHUNK: usize = 256 * 1024;

/// One path of the picks, as `describe` named it and this command checked
/// it.
#[derive(Debug, Clone)]
pub(crate) struct Wanted {
    /// The path under `--into`, in Hugging Face's layout.
    pub(crate) path: String,
    pub(crate) commit: String,
    /// The file's path in its snapshot.
    pub(crate) in_snapshot: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

/// One blob to have, and the paths that link to it.
#[derive(Debug, Clone)]
pub(crate) struct Blob {
    pub(crate) repository: RepoId,
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    pub(crate) paths: Vec<Wanted>,
}

/// Why `describe`'s answer cannot be pulled yet, or at all.
pub(crate) enum Unplanned {
    /// A pick not verified, or a file without its SHA-256: the one answer a
    /// script waits on.
    NotVerified(String),
    /// No pick at all.
    NotPicked,
    /// An answer out of its shape: a path, a blob or a size.
    Fault(String),
}

/// **Step 1's checks**: every pick verified and every file whole, every
/// path a snapshot path of its own repository and commit, and every blob a
/// blob's name, before any byte. Blobs are keyed by repository, as the
/// layout keeps them.
pub(crate) fn plan(described: &Described) -> Result<Vec<Blob>, Unplanned> {
    let Some(models) = &described.models else {
        return Err(Unplanned::NotPicked);
    };
    let mut blobs: BTreeMap<(String, String), Blob> = BTreeMap::new();
    for (role, model) in models {
        if model.pull != "verified" {
            return Err(Unplanned::NotVerified(format!(
                "the {role}'s pull is {}",
                model.pull
            )));
        }
        let Some(repository) = RepoId::parse(&model.repository) else {
            return Err(Unplanned::Fault(format!(
                "the {role}'s repository is out of its shape"
            )));
        };
        if !is_commit(&model.commit) {
            return Err(Unplanned::Fault(format!(
                "the {role}'s commit is out of its shape"
            )));
        }
        let prefix = format!(
            "models--{}--{}/snapshots/{}/",
            repository.owner(),
            repository.name(),
            model.commit
        );
        for file in &model.files {
            let Some(sha256) = file.sha256.clone() else {
                return Err(Unplanned::NotVerified(format!(
                    "{} carries no SHA-256 yet",
                    file.path
                )));
            };
            if !is_hex(&sha256, &[64]) {
                return Err(Unplanned::Fault(format!(
                    "{}'s SHA-256 is out of its shape",
                    file.path
                )));
            }
            if !is_hex(&file.blob, &[40, 64]) {
                return Err(Unplanned::Fault(format!(
                    "{}'s blob is not a blob's name",
                    file.path
                )));
            }
            let in_snapshot = match file.path.strip_prefix(&prefix) {
                Some(rest) if is_repo_path(rest) => rest.to_owned(),
                _ => {
                    return Err(Unplanned::Fault(format!(
                        "{} is not a path in its snapshot",
                        file.path
                    )));
                }
            };
            let wanted = Wanted {
                path: file.path.clone(),
                commit: model.commit.clone(),
                in_snapshot,
                bytes: file.bytes,
                sha256: sha256.clone(),
            };
            let key = (model.repository.clone(), file.blob.clone());
            match blobs.get_mut(&key) {
                Some(blob) if blob.bytes == file.bytes && blob.sha256 == sha256 => {
                    blob.paths.push(wanted);
                }
                Some(_) => {
                    return Err(Unplanned::Fault(format!(
                        "two paths name the blob {} with different contents",
                        file.blob
                    )));
                }
                None => {
                    blobs.insert(
                        key,
                        Blob {
                            repository: repository.clone(),
                            name: file.blob.clone(),
                            bytes: file.bytes,
                            sha256,
                            paths: vec![wanted],
                        },
                    );
                }
            }
        }
    }
    Ok(blobs.into_values().collect())
}

fn is_hex(text: &str, lengths: &[usize]) -> bool {
    lengths.contains(&text.len()) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Where a blob stands on the box before any byte.
pub(crate) enum Found {
    /// The blob stands and hashes to its SHA-256, seen as this inode at this
    /// size and these times before it was hashed.
    Present(Seen),
    /// A partial of this many bytes, hashed again, to resume, seen as this
    /// inode at this size and these times before it was hashed.
    Partial(u64, Box<Hasher>, Seen),
    /// Nothing yet.
    Missing,
}

/// **What a blob was seen as** when it was hashed: its inode, size and
/// times, so a later look finds whether it is still that file unchanged
/// without hashing it again. A write or a mode change moves its change time,
/// which no unprivileged writer can set back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    dev: u64,
    ino: u64,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

impl Seen {
    fn of(meta: &std::fs::Metadata) -> Seen {
        use std::os::unix::fs::MetadataExt;
        Seen {
            dev: meta.dev(),
            ino: meta.ino(),
            size: meta.size(),
            mtime: (meta.mtime(), meta.mtime_nsec()),
            ctime: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

/// **A `present` blob looked at again before its paths are linked** (Spec
/// 8.3; #258's third review): step 2 hashed it, and earlier blobs may have
/// taken hours to transfer since. Where it stands as the file step 2 saw,
/// unchanged, it is still present and is not read again; otherwise it is
/// found again, hashed or resumed or missing, and fetched as any other blob
/// (a folder gone with it is missing, made again by the caller once the
/// room is checked; the Planner's point 8 of 2026-11-30). What is left is
/// the moment between this look and the link.
pub(crate) fn present_again(
    cache: &Cache,
    root: &Dir,
    blob: &Blob,
    seen: Seen,
) -> anyhow::Result<Found> {
    let Some(dir) = root.walk(&blobs_rel(cache, blob)?, Make::No)? else {
        return Ok(Found::Missing);
    };
    match dir.open(&blob.name, libc::O_PATH, 0) {
        Ok(file) if Seen::of(&file.metadata()?) == seen => return Ok(Found::Present(seen)),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    found(cache, Some(&dir), blob, None)
}

/// **A partial looked at again before it resumes** (#258's fourth review):
/// as a present blob is, since the hours an earlier blob's transfer takes
/// leave its folder or its partial time to go. Where the partial stands as
/// the file step 2 hashed, unchanged, it resumes from the offset and hasher
/// step 2 found; otherwise it is found again, so a partial gone, its folder
/// with it or not, starts at offset zero with a fresh hasher, never asking
/// the console for an offset no partial holds.
pub(crate) fn partial_again(
    cache: &Cache,
    root: &Dir,
    blob: &Blob,
    held: u64,
    hasher: Box<Hasher>,
    seen: Seen,
) -> anyhow::Result<Found> {
    let Some(dir) = root.walk(&blobs_rel(cache, blob)?, Make::No)? else {
        return Ok(Found::Missing);
    };
    match dir.open(&partial_name(blob), libc::O_PATH, 0) {
        Ok(file) if Seen::of(&file.metadata()?) == seen => {
            return Ok(Found::Partial(held, hasher, seen));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    found(cache, Some(&dir), blob, None)
}

/// **A verified blob's mode set to 0644**, answered as it then stands.
/// `verified` is how it stood before its bytes were hashed. The mode's change
/// moves the change time, which is what tells of a write. So the file is
/// compared whole just before the change, and by its size and modification
/// time just after it: what is answered describes the bytes that were hashed,
/// or nothing is.
fn readable(
    handle: &std::fs::File,
    verified: &std::fs::Metadata,
) -> anyhow::Result<std::fs::Metadata> {
    const CHANGED: &str = "it changed after its bytes were hashed; it is left as it is";
    let hashed = Seen::of(verified);
    anyhow::ensure!(Seen::of(&handle.metadata()?) == hashed, CHANGED);
    crate::link::dir_at::set_mode(handle, 0o644)?;
    let left = handle.metadata()?;
    let now = Seen::of(&left);
    let ctime = now.ctime;
    anyhow::ensure!(now == Seen { ctime, ..hashed }, CHANGED);
    Ok(left)
}

/// **Step 2**: the blob, where it stands, hashed; else the partial, hashed
/// again; else nothing. A link at either name, or a blob that stands with
/// other bytes, is a fault, since the box never removes a file it did not
/// write. A partial longer than its blob is this command's own and is
/// removed. **With a memory** (the transfer's), a blob standing as it was
/// remembered is found without reading it, and one hashed is remembered;
/// where the cache sets modes, a found blob of another mode is set 0644,
/// through its own descriptor.
///
/// **Every name is read in the blobs folder's own descriptor** (#258's
/// second review), walked from the locked place without following a link,
/// so a folder swapped between the walk and a read is never followed.
/// `None` is a folder that does not stand, where nothing does.
pub(crate) fn found(
    cache: &Cache,
    dir: Option<&Dir>,
    blob: &Blob,
    memory: Option<&mut Verified>,
) -> anyhow::Result<Found> {
    let Some(dir) = dir else {
        return Ok(Found::Missing);
    };
    let at = cache.blob(&blob.repository, &blob.name)?;
    match dir.standing(&blob.name)? {
        Some(Standing::File(_)) => {
            // A handle by `O_PATH`, for the inode's metadata and mode
            // alone: a remembered blob is never opened to read, whatever
            // its mode.
            let handle = dir.open(&blob.name, libc::O_PATH, 0)?;
            let meta = handle.metadata()?;
            anyhow::ensure!(
                meta.is_file(),
                "{} stands and is not a regular file",
                at.display()
            );
            let known = memory
                .as_deref()
                .is_some_and(|m| m.knows(&at, &meta, &blob.sha256));
            if !known {
                use std::os::unix::fs::MetadataExt;
                let mut file = dir.open(&blob.name, libc::O_RDONLY | libc::O_NONBLOCK, 0)?;
                let opened = file.metadata()?;
                anyhow::ensure!(
                    opened.is_file() && (opened.dev(), opened.ino()) == (meta.dev(), meta.ino()),
                    "{} changed while it was opened; it is left as it is",
                    at.display()
                );
                let (hasher, read) = hash_from_start(&mut file, blob.bytes, false)?;
                anyhow::ensure!(
                    read == blob.bytes && hasher.finish().0 == blob.sha256,
                    "{} stands and is not the blob's bytes; it is left as it is",
                    at.display()
                );
            }
            let mut seen = Seen::of(&meta);
            let mut left = meta.clone();
            if cache.modes() {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o7777 != 0o644 {
                    // The mode's change moves the change time: the look
                    // before the link compares with the inode as left, and
                    // so does the memory.
                    left = readable(&handle, &meta)
                        .map_err(|why| anyhow::anyhow!("{}: {why}", at.display()))?;
                    seen = Seen::of(&left);
                }
            }
            if let Some(memory) = memory {
                memory.remember(&at, &left, &blob.sha256);
            }
            return Ok(Found::Present(seen));
        }
        Some(Standing::Link | Standing::Other) => {
            anyhow::bail!("{} stands and is not a regular file", at.display())
        }
        None => {}
    }
    let partial = cache.incomplete(&blob.repository, &blob.name)?;
    let name = partial_name(blob);
    match dir.standing(&name)? {
        Some(Standing::File(len)) => {
            if len > blob.bytes {
                remove_partial(dir, &name, &partial)?;
                return Ok(Found::Missing);
            }
            let mut file = dir.open(&name, libc::O_RDONLY | libc::O_NONBLOCK, 0)?;
            let meta = file.metadata()?;
            anyhow::ensure!(
                meta.is_file(),
                "{} stands and is not a regular file",
                partial.display()
            );
            let (hasher, read) = hash_from_start(&mut file, blob.bytes, false)?;
            resumed(&partial, read, hasher, blob.bytes, Seen::of(&meta))
        }
        Some(Standing::Link | Standing::Other) => {
            anyhow::bail!("{} stands and is not a regular file", partial.display())
        }
        None => Ok(Found::Missing),
    }
}

/// How a walk makes a missing folder in `cache`: with the transfer's
/// modes where it sets them.
pub(crate) fn make_in(cache: &Cache) -> Make {
    if cache.modes() {
        Make::Shared
    } else {
        Make::Yes
    }
}

/// **The folders that stand already, opened to readers** (Spec 8.3): each
/// folder below the place on the way to a blob or to one of its paths gets
/// read and search for all where it lacks them, so the agent's account reads
/// under a folder an earlier run made under a tight umask. No folder loses a
/// bit, and the place itself is the operator's and is not changed. Each is
/// opened in its parent's descriptor without following a link. The walk ends
/// at a name that is missing or is no folder, which the transfer's own steps
/// judge. A folder whose mode cannot be set is the error, named below the
/// place.
pub(crate) fn open_to_readers(cache: &Cache, root: &Dir, blobs: &[Blob]) -> Result<(), String> {
    for blob in blobs {
        if let Ok(rel) = blobs_rel(cache, blob) {
            open_along(cache, root, &rel)?;
        }
        for wanted in &blob.paths {
            if let Ok(place) = cache.snapshot(&blob.repository, &wanted.commit, &wanted.in_snapshot)
                && let Ok((folder, _)) = snapshot_rel(cache, &place)
            {
                open_along(cache, root, &folder)?;
            }
        }
    }
    Ok(())
}

/// Each folder of `rel` below `root` that stands, opened to readers.
fn open_along(cache: &Cache, root: &Dir, rel: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let Ok(mut at) = root.try_clone() else {
        return Ok(());
    };
    let mut walked = std::path::PathBuf::new();
    for component in rel.components() {
        let Some(name) = component.as_os_str().to_str() else {
            break;
        };
        walked.push(name);
        let Ok(folder) = at.open(name, libc::O_PATH | libc::O_DIRECTORY, 0) else {
            break;
        };
        let set = folder.metadata().and_then(|meta| {
            let mode = meta.permissions().mode() & 0o7777;
            if mode & 0o055 == 0o055 {
                return Ok(());
            }
            #[cfg(test)]
            if MODES_FAIL
                .lock()
                .unwrap()
                .contains(&cache.root().join(&walked))
            {
                return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
            }
            #[cfg(not(test))]
            let _ = cache;
            crate::link::dir_at::set_mode(&folder, mode | 0o055)
        });
        set.map_err(|e| {
            format!(
                "the folder {} in the models place cannot be given read and search for all: {e}",
                walked.display()
            )
        })?;
        let Ok(next) = Dir::of(&folder) else {
            break;
        };
        at = next;
    }
    Ok(())
}

/// The folders whose mode a test makes `open_along` fail to set, since a
/// test makes no folder of another account's.
#[cfg(test)]
pub(crate) static MODES_FAIL: std::sync::Mutex<Vec<std::path::PathBuf>> =
    std::sync::Mutex::new(Vec::new());

/// A blob's partial's name in its blobs folder, the cache's own.
fn partial_name(blob: &Blob) -> String {
    format!("{}{}", blob.name, crate::hugging_face::cache::INCOMPLETE)
}

/// A blob's repository's blobs folder, relative to the place.
pub(crate) fn blobs_rel(cache: &Cache, blob: &Blob) -> anyhow::Result<std::path::PathBuf> {
    let rel = cache
        .blobs(&blob.repository)
        .strip_prefix(cache.root())
        .map(Path::to_path_buf)
        .map_err(|_| anyhow::anyhow!("a blobs folder outside the place"))?;
    anyhow::ensure!(
        rel.components().next().is_some(),
        "a blobs folder that is the place itself"
    );
    Ok(rel)
}

/// **A partial of this command's removed**, the one unlink of its own
/// partials. A test makes it fail under a folder it names, whatever the
/// test process's privileges (#258's review: a mode does not stop a
/// process holding `CAP_DAC_OVERRIDE`).
fn remove_partial(dir: &Dir, name: &str, shown: &Path) -> std::io::Result<()> {
    #[cfg(any(test, feature = "stand-ins"))]
    if UNLINKS_FAIL
        .lock()
        .unwrap()
        .iter()
        .any(|under| shown.starts_with(under))
    {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    #[cfg(not(test))]
    let _ = shown;
    dir.unlink(name)
}

/// The acts a test runs once between step 2's walk and its read, by the
/// place they are for.
#[cfg(any(test, feature = "stand-ins"))]
type AfterWalk = Vec<(std::path::PathBuf, Box<dyn FnOnce() + Send>)>;
#[cfg(any(test, feature = "stand-ins"))]
static AFTER_WALK: std::sync::Mutex<AfterWalk> = std::sync::Mutex::new(Vec::new());

/// **A test's lever**: `act` runs once, the first time a pull into `into`
/// has walked to a blobs folder and before it reads in it.
#[cfg(any(test, feature = "stand-ins"))]
pub fn after_walk_into(into: &Path, act: impl FnOnce() + Send + 'static) {
    AFTER_WALK
        .lock()
        .unwrap()
        .push((into.to_path_buf(), Box::new(act)));
}

#[cfg(any(test, feature = "stand-ins"))]
fn after_walk(into: &Path) {
    let act = {
        let mut acts = AFTER_WALK.lock().unwrap();
        acts.iter()
            .position(|(at, _)| at == into)
            .map(|i| acts.remove(i).1)
    };
    if let Some(act) = act {
        act();
    }
}

#[cfg(any(test, feature = "stand-ins"))]
static BEFORE_RECHECK: std::sync::Mutex<AfterWalk> = std::sync::Mutex::new(Vec::new());

/// **A test's lever**: `act` runs once, the first time a pull into `into`
/// (a transfer: its cache's root) looks again at a blob step 2 found
/// present or partial, before it looks.
#[cfg(any(test, feature = "stand-ins"))]
pub fn before_recheck_into(into: &Path, act: impl FnOnce() + Send + 'static) {
    BEFORE_RECHECK
        .lock()
        .unwrap()
        .push((into.to_path_buf(), Box::new(act)));
}

#[cfg(any(test, feature = "stand-ins"))]
static BEFORE_SCAN: std::sync::Mutex<AfterWalk> = std::sync::Mutex::new(Vec::new());

/// **A test's lever**: `act` runs once, the first time a transfer into
/// `into` (its cache's root) looks at what stands, at its step 2.
#[cfg(any(test, feature = "stand-ins"))]
pub fn before_scan_into(into: &Path, act: impl FnOnce() + Send + 'static) {
    BEFORE_SCAN
        .lock()
        .unwrap()
        .push((into.to_path_buf(), Box::new(act)));
}

#[cfg(any(test, feature = "stand-ins"))]
pub(crate) fn before_scan(into: &Path) {
    let act = {
        let mut acts = BEFORE_SCAN.lock().unwrap();
        acts.iter()
            .position(|(at, _)| at == into)
            .map(|i| acts.remove(i).1)
    };
    if let Some(act) = act {
        act();
    }
}

#[cfg(any(test, feature = "stand-ins"))]
pub(crate) fn before_recheck(into: &Path) {
    let act = {
        let mut acts = BEFORE_RECHECK.lock().unwrap();
        acts.iter()
            .position(|(at, _)| at == into)
            .map(|i| acts.remove(i).1)
    };
    if let Some(act) = act {
        act();
    }
}

/// The folders under which a test makes `remove_partial` fail.
#[cfg(any(test, feature = "stand-ins"))]
static UNLINKS_FAIL: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// **A test's lever**: every partial's unlink under `under` fails until the
/// answer is dropped.
#[cfg(any(test, feature = "stand-ins"))]
pub fn fail_unlinks_under(under: &Path) -> UnlinksFail {
    UNLINKS_FAIL.lock().unwrap().push(under.to_path_buf());
    UnlinksFail(under.to_path_buf())
}

#[cfg(any(test, feature = "stand-ins"))]
pub struct UnlinksFail(std::path::PathBuf);

#[cfg(any(test, feature = "stand-ins"))]
impl Drop for UnlinksFail {
    fn drop(&mut self) {
        UNLINKS_FAIL.lock().unwrap().retain(|p| p != &self.0);
    }
}

/// **A partial's bytes, hashed, taken to resume from** only where they are
/// no more than its blob's: a partial that grew past them between its
/// length's check and its hash is not the command's to trust, and is a
/// fault, left as it is.
fn resumed(
    partial: &Path,
    read: u64,
    hasher: Hasher,
    bytes: u64,
    seen: Seen,
) -> anyhow::Result<Found> {
    anyhow::ensure!(
        read <= bytes,
        "{} grew past its blob's {bytes} bytes while it was read; it is left as it is",
        partial.display()
    );
    Ok(Found::Partial(read, Box::new(hasher), seen))
}

/// What a blob in this state still needs written.
pub(crate) fn need(blob: &Blob, state: &Found) -> u64 {
    match state {
        Found::Present(_) => 0,
        Found::Partial(held, _, _) => blob.bytes.saturating_sub(*held),
        Found::Missing => blob.bytes,
    }
}

/// **A snapshot's place, free for the box's link** (Spec 8.3): nothing
/// stands there, or a link does, which the box replaces. Anything else, a
/// file copied there by hand or a folder, the box did not write and never
/// removes: a fault naming the place, which is left as it is.
///
/// Read in the snapshot folder's own descriptor, walked from the locked
/// place without following a link (#258's second review); a folder that
/// does not stand holds nothing.
pub(crate) fn place_free(
    cache: &Cache,
    root: &Dir,
    repository: &RepoId,
    wanted: &Wanted,
) -> anyhow::Result<()> {
    let place = cache.snapshot(repository, &wanted.commit, &wanted.in_snapshot)?;
    let (folder, name) = snapshot_rel(cache, &place)?;
    let Some(dir) = root.walk(&folder, Make::No)? else {
        return Ok(());
    };
    match dir.standing(&name)? {
        Some(Standing::Link) | None => Ok(()),
        Some(_) => anyhow::bail!(
            "{} stands and is not a link; the box never removes a file it did not write, so it is left as it is",
            place.display()
        ),
    }
}

/// A snapshot's file's folder, relative to the place, and its name.
fn snapshot_rel(cache: &Cache, place: &Path) -> anyhow::Result<(std::path::PathBuf, String)> {
    let rel = place
        .strip_prefix(cache.root())
        .map_err(|_| anyhow::anyhow!("a snapshot's place outside the place"))?;
    let name = rel
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow::anyhow!("a snapshot's file has no name"))?
        .to_owned();
    Ok((
        rel.parent().map(Path::to_path_buf).unwrap_or_default(),
        name,
    ))
}

/// **A snapshot's link written** in the snapshot folder's own descriptor,
/// walked from the locked place and made where it is missing: written
/// under a random name and renamed over its place, as the cache's own
/// `link` does by path. **A link that already names its target is left as
/// it stands** (Spec 8.3, the pull's duty): from the pull's end to the
/// first load nothing along a path the model's check resolves is changed,
/// so a second pull or transfer over a laid tree writes no link.
pub(crate) fn link_at(
    cache: &Cache,
    root: &Dir,
    blob: &Blob,
    wanted: &Wanted,
) -> anyhow::Result<()> {
    let place = cache.snapshot(&blob.repository, &wanted.commit, &wanted.in_snapshot)?;
    let (folder, name) = snapshot_rel(cache, &place)?;
    let dir = root
        .walk(&folder, make_in(cache))?
        .ok_or_else(|| anyhow::anyhow!("the snapshot's folder could not be made"))?;
    let target = crate::hugging_face::cache::relative_target(&wanted.in_snapshot, &blob.name);
    if dir.read_link(&name)?.as_deref() == Some(target.as_bytes()) {
        return Ok(());
    }
    let mut tag = [0u8; 8];
    getrandom::fill(&mut tag).expect("the operating system's random source answers");
    let staged = format!(".weaver-web-link-{}", crate::link::names::hex(&tag));
    dir.symlink(&target, &staged)?;
    if let Err(e) = dir.rename(&staged, &name) {
        let _ = dir.unlink(&staged);
        return Err(e.into());
    }
    Ok(())
}

/// One file's line.
#[derive(Serialize)]
struct FileLine<'a> {
    path: &'a str,
    size: u64,
    /// The bytes this run took from the console for the path's blob, 0 for
    /// a second path of the same blob.
    sent: u64,
    sha256: &'a str,
    result: &'a str,
}

/// The whole's line when every file stands.
#[derive(Serialize)]
struct PulledLine {
    files: usize,
    present: usize,
    pulled: usize,
    sent: u64,
}

#[derive(Serialize)]
struct ReasonLine<'a> {
    reason: &'a str,
}

#[derive(Serialize)]
struct AddressLine<'a> {
    address: &'a str,
}

/// How one blob's fetch ended.
pub(crate) enum Fetched {
    /// Renamed into place, with the bytes this run took.
    Placed(u64),
    /// The digest differed: the partial is removed, or the removal's error
    /// where it remains.
    Mismatch(u64, Option<String>),
    Refused(Refusal, u64),
    Unreachable(String, u64),
    Fault(String, u64),
}

/// **`admin-con setup pull`** (Spec 8.3).
pub async fn setup_pull<O: Write, E: Write>(
    p: &mut Printer<O, E>,
    config: &Path,
    into: &Path,
) -> Status {
    setup_pull_paced(p, config, &Trust::connector(), into, Pace::default()).await
}

/// `setup pull` at `pace`, its config read under `trust`.
pub async fn setup_pull_paced<O: Write, E: Write>(
    p: &mut Printer<O, E>,
    config: &Path,
    trust: &Trust,
    into: &Path,
    pace: Pace,
) -> Status {
    // **A place with no `..` component** (#276's review; Spec 8.3), refused
    // before anything is read: the place is reached by a walk that never
    // follows a link and never climbs.
    if crate::link::dir_at::through_parent(into) {
        return p.ended(
            Status::Usage,
            &crate::link::dir_at::ThroughParent(format!("--into {}", into.display())).to_string(),
        );
    }
    let link = match crate::link::box_commands::setup_link(config, trust) {
        Ok(link) => link,
        Err(why) => return p.ended(Status::Usage, &why),
    };
    let cache = match Cache::at(into) {
        Ok(cache) => cache,
        Err(e) => {
            return p.ended(
                Status::Usage,
                &format!("--into {}: {e:#}", into.display()).replace("model_cache", "--into"),
            );
        }
    };
    // **One writer in the place at a time** (#258's review): two runs that
    // both plan a missing blob would append to one partial, or one would
    // truncate what the other wrote. The lock is on the directory's own
    // descriptor, held to the run's end and never waited for, so it leaves
    // no file behind; a second run is refused before it reads anything.
    let place: Place = match lock_place(into) {
        Ok(place) => std::sync::Arc::new(place),
        Err(why) => return p.ended(Status::Fault, &why),
    };
    let root = match Dir::of(&place) {
        Ok(root) => root,
        Err(e) => return p.ended(Status::Fault, &format!("--into {}: {e}", into.display())),
    };
    let address = link.config().server.clone();
    let agent = link.config().agent.clone();

    // 1. `describe`.
    let ask = FromClient::Setup {
        agent: agent.clone(),
        plane: Plane::Admin,
        ask: SetupAsk::Describe,
    };
    let described = match link.ask_within(ask, pace.ask).await {
        Asked::Answer(ToClient::Described { described }) => *described,
        Asked::Answer(ToClient::Refusal { reason }) => {
            return p.outcome(
                Status::Refused,
                "refused",
                &ReasonLine {
                    reason: reason.as_str(),
                },
            );
        }
        Asked::Answer(other) => {
            return p.ended(
                Status::Fault,
                &format!(
                    "the console answered describe with a {} frame",
                    crate::link::frames::to_client_name(&other)
                ),
            );
        }
        Asked::Unreachable(why) => {
            p.reason(&why);
            return p.outcome(
                Status::Unreachable,
                "unreachable",
                &AddressLine { address: &address },
            );
        }
        Asked::Fault(why) | Asked::Ended(why) => return p.ended(Status::Fault, &why),
    };
    let blobs = match plan(&described) {
        Ok(blobs) => blobs,
        Err(Unplanned::NotVerified(why)) => {
            p.reason(&why);
            return p.outcome(
                Status::Refused,
                "refused",
                &ReasonLine {
                    reason: Refusal::NotVerified.as_str(),
                },
            );
        }
        Err(Unplanned::NotPicked) => {
            p.reason("no model is picked: pick it in Weaver Web first");
            return p.outcome(
                Status::Refused,
                "refused",
                &ReasonLine {
                    reason: Refusal::NotPicked.as_str(),
                },
            );
        }
        Err(Unplanned::Fault(why)) => return p.ended(Status::Fault, &why),
    };

    // 2. What stands.
    let mut states = Vec::with_capacity(blobs.len());
    for blob in &blobs {
        for wanted in &blob.paths {
            if let Err(e) = place_free(&cache, &root, &blob.repository, wanted) {
                return p.ended(Status::Fault, &format!("{e:#}"));
            }
        }
        // **No link on the way to the blob** (#258's reviews): `found`
        // reads and may remove a partial, so a linked `models--*` or
        // `blobs` directory would take it outside the place. The folder is
        // walked from the locked place's descriptor, never made, so a pull
        // short of room still writes nothing, and `found` reads in it.
        let dir = match blobs_rel(&cache, blob).and_then(|rel| root.walk(&rel, Make::No)) {
            Ok(dir) => dir,
            Err(e) => return p.ended(Status::Fault, &format!("{e:#}")),
        };
        #[cfg(any(test, feature = "stand-ins"))]
        after_walk(into);
        match found(&cache, dir.as_ref(), blob, None) {
            Ok(state) => states.push(state),
            Err(e) => return p.ended(Status::Fault, &format!("{e:#}")),
        }
    }

    // 3. The room, before any byte.
    let left: u64 = blobs
        .iter()
        .zip(&states)
        .map(|(blob, state)| need(blob, state))
        .sum();
    // Every blob not standing whole has its folder made, an empty one's
    // too, though it adds nothing to the room (#258's second review's own
    // check): its partial is made in that folder at step 4.
    for (blob, state) in blobs.iter().zip(&states) {
        if matches!(state, Found::Present(_)) {
            continue;
        }
        if let Err(e) = blobs_rel(&cache, blob).and_then(|rel| root.walk(&rel, make_in(&cache))) {
            return p.ended(Status::Fault, &format!("{e:#}"));
        }
    }
    if left > 0 {
        match root.free_space() {
            Ok(free) if free >= left => {}
            Ok(free) => {
                return p.ended(
                    Status::Fault,
                    &format!(
                        "{} has {free} bytes free and the pull has {left} left to write; nothing was written",
                        into.display()
                    ),
                );
            }
            Err(e) => {
                return p.ended(
                    Status::Fault,
                    &format!("the free space of {}: {e}", into.display()),
                );
            }
        }
    }

    // 4 to 6. Each blob, then its paths. What each blob still needed at
    // step 3, so a blob fetched again after it was found present is checked
    // against the room with every later blob's need (the code review of
    // #258's third round).
    let needs: Vec<u64> = blobs
        .iter()
        .zip(&states)
        .map(|(blob, state)| need(blob, state))
        .collect();
    let (mut present, mut pulled, mut sent_all) = (0usize, 0usize, 0u64);
    let mut failed: Option<String> = None;
    for (i, (blob, state)) in blobs.iter().zip(states).enumerate() {
        // **The folder made where it went since step 3** (#258's fourth
        // review), the room for what is fetched into it checked first: at
        // step 3 for a blob unchanged since, and below for one looked at
        // again and changed.
        let dir = || match blobs_rel(&cache, blob).and_then(|rel| root.walk(&rel, make_in(&cache)))
        {
            Ok(Some(dir)) => Ok(dir),
            Ok(None) => Err(Fetched::Fault(
                format!("{}: the blobs folder could not be made", blob.paths[0].path),
                0,
            )),
            Err(e) => Err(Fetched::Fault(format!("{e:#}"), 0)),
        };
        // A blob found present or partial at step 2 is looked at again, and
        // one changed since is checked against the room with every later
        // blob's need (the code review of #258's third round, the Planner's
        // point 8 and #258's fourth review).
        let looked = match state {
            Found::Missing => Ok((Found::Missing, false)),
            Found::Present(seen) => {
                #[cfg(any(test, feature = "stand-ins"))]
                before_recheck(into);
                present_again(&cache, &root, blob, seen).map(|state| {
                    let same = matches!(state, Found::Present(now) if now == seen);
                    (state, !same)
                })
            }
            Found::Partial(held, hasher, seen) => {
                #[cfg(any(test, feature = "stand-ins"))]
                before_recheck(into);
                partial_again(&cache, &root, blob, held, hasher, seen).map(|state| {
                    let same =
                        matches!(&state, Found::Partial(h, _, now) if *h == held && *now == seen);
                    (state, !same)
                })
            }
        };
        let state = looked.and_then(|(state, changed)| {
            let need = need(blob, &state);
            if changed && need > 0 {
                let left = needs[i + 1..]
                    .iter()
                    .try_fold(need, |sum, later| sum.checked_add(*later))
                    .ok_or_else(|| anyhow::anyhow!("the bytes left pass a u64"))?;
                let free = root.free_space()?;
                anyhow::ensure!(
                    free >= left,
                    "it is gone or changed since step 2, and {} has {free} bytes free with {left} left to write; it was not fetched again",
                    into.display()
                );
            }
            Ok(state)
        });
        let fetched = match state {
            Err(e) => Some(Fetched::Fault(
                format!("{}: looked at again: {e:#}", blob.paths[0].path),
                0,
            )),
            Ok(Found::Present(_)) => None,
            Ok(Found::Partial(held, hasher, _)) => Some(match dir() {
                Ok(dir) => {
                    fetch(
                        &link,
                        &agent,
                        &cache,
                        &place,
                        &dir,
                        blob,
                        (held, *hasher),
                        pace,
                        &Source::Plain,
                        None,
                    )
                    .await
                }
                Err(fault) => fault,
            }),
            Ok(Found::Missing) => Some(match dir() {
                Ok(dir) => {
                    fetch(
                        &link,
                        &agent,
                        &cache,
                        &place,
                        &dir,
                        blob,
                        (0, Hasher::new(blob.bytes, false)),
                        pace,
                        &Source::Plain,
                        None,
                    )
                    .await
                }
                Err(fault) => fault,
            }),
        };
        let (result, sent) = match &fetched {
            None => ("present", 0),
            Some(Fetched::Placed(sent)) => ("pulled", *sent),
            Some(Fetched::Mismatch(sent, _)) => ("mismatch", *sent),
            Some(Fetched::Refused(_, sent)) => ("refused", *sent),
            Some(Fetched::Unreachable(_, sent)) => ("unreachable", *sent),
            Some(Fetched::Fault(_, sent)) => ("failed", *sent),
        };
        sent_all += sent;
        let placed = matches!(fetched, None | Some(Fetched::Placed(_)));
        for (i, wanted) in blob.paths.iter().enumerate() {
            let mut result = result;
            if placed {
                if let Err(e) = place_free(&cache, &root, &blob.repository, wanted)
                    .and_then(|()| link_at(&cache, &root, blob, wanted))
                {
                    p.reason(&format!("linking {}: {e:#}", wanted.path));
                    result = "failed";
                    failed.get_or_insert_with(|| format!("{} could not be linked", wanted.path));
                } else if fetched.is_none() {
                    present += 1;
                } else {
                    pulled += 1;
                }
            }
            let line = FileLine {
                path: &wanted.path,
                size: wanted.bytes,
                sent: if i == 0 { sent } else { 0 },
                sha256: &wanted.sha256,
                result,
            };
            if let Err(why) = p.line("file", &line) {
                p.reason(&why);
                failed.get_or_insert(why);
            }
        }
        match fetched {
            Some(Fetched::Mismatch(_, ref unremoved)) => {
                let why = match unremoved {
                    None => format!(
                        "{}: its bytes do not hash to describe's SHA-256; the partial is removed",
                        blob.paths[0].path
                    ),
                    Some(e) => format!(
                        "{}: its bytes do not hash to describe's SHA-256; the partial {} remains: {e}",
                        blob.paths[0].path,
                        cache
                            .incomplete(&blob.repository, &blob.name)
                            .map(|at| at.display().to_string())
                            .unwrap_or_default()
                    ),
                };
                p.reason(&why);
                failed.get_or_insert(why);
            }
            // **A fault already met keeps its precedence** (#258's review): a
            // later refusal or an unreachable console ends the run, and the
            // run ends `fault` naming the first.
            Some(Fetched::Refused(reason, _)) if failed.is_some() => {
                p.reason(&format!("then refused {}", reason.as_str()));
                return p.ended(Status::Fault, failed.as_deref().unwrap_or_default());
            }
            Some(Fetched::Unreachable(why, _)) if failed.is_some() => {
                p.reason(&why);
                return p.ended(Status::Fault, failed.as_deref().unwrap_or_default());
            }
            Some(Fetched::Refused(reason, _)) => {
                return p.outcome(
                    Status::Refused,
                    "refused",
                    &ReasonLine {
                        reason: reason.as_str(),
                    },
                );
            }
            Some(Fetched::Unreachable(why, _)) => {
                p.reason(&why);
                return p.outcome(
                    Status::Unreachable,
                    "unreachable",
                    &AddressLine { address: &address },
                );
            }
            Some(Fetched::Fault(why, _)) => return p.ended(Status::Fault, &why),
            None | Some(Fetched::Placed(_)) => {}
        }
    }
    if let Some(why) = failed {
        return p.ended(Status::Fault, &why);
    }
    p.outcome(
        Status::Done,
        "pulled",
        &PulledLine {
            files: present + pulled,
            present,
            pulled,
            sent: sent_all,
        },
    )
}

/// **Steps 4 to 6 for one blob**: asks from `held`, the bytes the partial
/// holds and `hasher` has seen, writes and hashes what comes, retries a cut
/// or a stall from the bytes written, and renames only on a match. Each
/// file is asked from `source`, and its bytes held reported to `progress`.
/// Every name is the blob folder `dir`'s, walked from the locked place.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn fetch(
    link: &crate::link::client::Link,
    agent: &str,
    cache: &Cache,
    place: &Place,
    dir: &Dir,
    blob: &Blob,
    (mut held, mut hasher): (u64, Hasher),
    pace: Pace,
    source: &Source,
    progress: Option<&Progress>,
) -> Fetched {
    let partial = match cache.incomplete(&blob.repository, &blob.name) {
        Ok(path) => path,
        Err(e) => return Fetched::Fault(format!("{e:#}"), 0),
    };
    let mut sent = 0u64;
    let mut setbacks = 0u32;
    // What this file has waited on a busy console. As the setbacks, it is
    // counted over the whole file, and a byte that comes does not start it
    // anew.
    let mut busy_waited = Duration::ZERO;
    let mut buffer = vec![0u8; CHUNK];
    while held < blob.bytes {
        let setback = |why: String, setbacks: &mut u32| -> Option<String> {
            *setbacks += 1;
            (*setbacks >= pace.setbacks).then(|| {
                format!(
                    "{}: {why}; the {} setback fails the pull",
                    blob.paths[0].path,
                    ordinal(*setbacks)
                )
            })
        };
        let ask = FromClient::Setup {
            agent: agent.to_owned(),
            plane: Plane::Admin,
            ask: source.ask(&blob.name, held),
        };
        let mut serving = match link.pull_within(ask, pace.ask).await {
            Pulled::Serving(serving) => serving,
            // **`busy` is no setback**: a console serving other transfers is
            // not at fault and may stay so for long, so it is waited on at
            // its own pace, up to its own bound.
            Pulled::Asked(Asked::Answer(ToClient::Refusal {
                reason: Refusal::Busy,
            })) => {
                if busy_waited >= pace.busy_limit {
                    return Fetched::Fault(
                        format!(
                            "{}: refused busy; the console was busy the whole {} s it was waited on, and the pull ends",
                            blob.paths[0].path,
                            busy_waited.as_secs_f64()
                        ),
                        sent,
                    );
                }
                tokio::time::sleep(pace.busy_pause).await;
                busy_waited += pace.busy_pause;
                continue;
            }
            // **`already_connected` is a setback too** (#258's review): the
            // console holds a setup claim until its connection's writer ends,
            // after the last byte, so this run's own describe or last file
            // can still hold it when the next ask arrives. A run beside
            // admin-con's own connection is refused at its describe, before
            // any pull, so the guard against two admin sessions stands.
            Pulled::Asked(Asked::Answer(ToClient::Refusal { reason }))
                if matches!(
                    reason,
                    Refusal::StoreUnavailable | Refusal::AlreadyConnected
                ) =>
            {
                if let Some(why) = setback(format!("refused {reason}"), &mut setbacks) {
                    return Fetched::Fault(why, sent);
                }
                tokio::time::sleep(pace.backoff * setbacks).await;
                continue;
            }
            Pulled::Asked(Asked::Answer(ToClient::Refusal { reason })) => {
                return Fetched::Refused(reason, sent);
            }
            Pulled::Asked(Asked::Answer(other)) => {
                return Fetched::Fault(
                    format!(
                        "the console answered a pull with a {} frame",
                        crate::link::frames::to_client_name(&other)
                    ),
                    sent,
                );
            }
            // A console that answered `busy` was reached, so a later dial
            // that fails is a setback.
            Pulled::Asked(Asked::Unreachable(why))
                if sent == 0 && setbacks == 0 && busy_waited.is_zero() =>
            {
                return Fetched::Unreachable(why, sent);
            }
            Pulled::Asked(Asked::Unreachable(why) | Asked::Ended(why) | Asked::Fault(why)) => {
                if let Some(why) = setback(why, &mut setbacks) {
                    return Fetched::Fault(why, sent);
                }
                tokio::time::sleep(pace.backoff * setbacks).await;
                continue;
            }
        };
        if serving.blob != blob.name || serving.bytes != blob.bytes || serving.offset != held {
            return Fetched::Fault(
                format!(
                    "{}: the console served {} of {} bytes from {}, and the pull asked {} of {} bytes from {held}",
                    blob.paths[0].path,
                    serving.blob,
                    serving.bytes,
                    serving.offset,
                    blob.name,
                    blob.bytes
                ),
                sent,
            );
        }
        let mut file = match open_partial(dir, &partial_name(blob), held, cache.modes()) {
            Ok(file) => file,
            Err(e) => return Fetched::Fault(format!("{}: {e}", partial.display()), sent),
        };
        let cut = loop {
            if held == blob.bytes {
                break None;
            }
            let want = usize::try_from(blob.bytes - held)
                .unwrap_or(usize::MAX)
                .min(CHUNK);
            let n = match tokio::time::timeout(pace.stall, serving.body.read(&mut buffer[..want]))
                .await
            {
                Ok(Ok(0)) => break Some(format!("the transfer was cut at byte {held}")),
                Ok(Ok(n)) => n,
                Ok(Err(e)) => break Some(format!("the transfer failed at byte {held}: {e}")),
                Err(_) => {
                    break Some(format!(
                        "no byte within {} s at byte {held}",
                        pace.stall.as_secs_f64()
                    ));
                }
            };
            // Counted as received, whether or not it can be written.
            sent += n as u64;
            // **Written off the runtime, the place's lock held** (#276's
            // review): the file and the buffer go to the blocking step and
            // come back with its answer.
            let step = {
                let (mut file, buffer) = (file, std::mem::take(&mut buffer));
                #[cfg(any(test, feature = "stand-ins"))]
                let into = cache.root().to_path_buf();
                held_blocking(place, move || {
                    #[cfg(any(test, feature = "stand-ins"))]
                    slow_write(&into);
                    let wrote = file.write_all(&buffer[..n]);
                    (file, buffer, wrote)
                })
            };
            let wrote;
            (file, buffer, wrote) = match step.await {
                Ok(back) => back,
                Err(why) => {
                    return Fetched::Fault(format!("writing {}: {why}", partial.display()), sent);
                }
            };
            if let Err(e) = wrote {
                return Fetched::Fault(format!("writing {}: {e}", partial.display()), sent);
            }
            hasher.update(&buffer[..n]);
            held += n as u64;
            if let Some(progress) = progress {
                progress.set(&blob.name, blob.bytes, held);
            }
        };
        if let Some(why) = cut {
            if let Some(why) = setback(why, &mut setbacks) {
                return Fetched::Fault(why, sent);
            }
            tokio::time::sleep(pace.backoff * setbacks).await;
            continue;
        }
        match held_blocking(place, move || file.sync_all()).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                return Fetched::Fault(format!("syncing {}: {e}", partial.display()), sent);
            }
            Err(why) => {
                return Fetched::Fault(format!("syncing {}: {why}", partial.display()), sent);
            }
        }
    }
    // **An empty blob has a partial too** (#258's review): no byte
    // crossed, so the loop made none, and the rename needs one.
    if blob.bytes == 0
        && let Err(e) = open_partial(dir, &partial_name(blob), 0, cache.modes())
    {
        return Fetched::Fault(format!("{}: {e}", partial.display()), sent);
    }
    if hasher.finish().0 != blob.sha256 {
        let unremoved = remove_partial(dir, &partial_name(blob), &partial)
            .err()
            .filter(|e| e.kind() != std::io::ErrorKind::NotFound)
            .map(|e| e.to_string());
        return Fetched::Mismatch(sent, unremoved);
    }
    // **The transfer's mode, set on the partial before the rename** (Spec
    // 8.3): made 0600 while it is written, the blob stands 0644. Set
    // through a descriptor opened in `dir` without following a link.
    if cache.modes() {
        use std::os::unix::fs::PermissionsExt;
        let set = dir
            .open(&partial_name(blob), libc::O_RDONLY | libc::O_NONBLOCK, 0)
            .and_then(|file| {
                if file.metadata()?.is_file() {
                    file.set_permissions(std::fs::Permissions::from_mode(0o644))
                } else {
                    Err(std::io::Error::other("the partial is not a regular file"))
                }
            });
        if let Err(e) = set {
            return Fetched::Fault(format!("setting {}'s mode: {e}", partial.display()), sent);
        }
    }
    if let Err(e) = dir.rename(&partial_name(blob), &blob.name) {
        return Fetched::Fault(
            format!("renaming {} into place: {e}", partial.display()),
            sent,
        );
    }
    Fetched::Placed(sent)
}

/// **The partial, opened to append at `held`**, without following a link:
/// created where `held` is 0, and checked to hold exactly `held` bytes, so
/// no byte lands at another offset than the console served. `private`, it
/// is created 0600, the transfer's while it is written, and **one resumed is
/// set 0600 on its descriptor before a byte is appended** (#276's review),
/// since a partial a plain pull left under its umask may stand 0644.
/// **Opened without
/// waiting** (`O_NONBLOCK`), so a FIFO raced in at its name fails the open,
/// or is refused as not a regular file, and never blocks the runtime.
pub(crate) fn open_partial(
    dir: &Dir,
    name: &str,
    held: u64,
    private: bool,
) -> std::io::Result<std::fs::File> {
    let create = if held == 0 { libc::O_CREAT } else { 0 };
    let mode = if private { 0o600 } else { 0o666 };
    let file = dir.open(
        name,
        libc::O_WRONLY | libc::O_APPEND | libc::O_NONBLOCK | create,
        mode,
    )?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::other("the partial is not a regular file"));
    }
    if meta.len() != held {
        if held == 0 {
            file.set_len(0)?;
        } else {
            return Err(std::io::Error::other(format!(
                "the partial holds {} bytes and the pull resumes from {held}",
                meta.len()
            )));
        }
    }
    if private {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

/// **The place's lock, shared** by the run that took it and by every
/// blocking step of it still running.
pub(crate) type Place = std::sync::Arc<std::fs::File>;

/// **Blocking work off the runtime, the place's lock held until it ends**
/// (#276's review). A file's write, a sync or a whole file's hash runs on a
/// blocking thread, so it never holds an async worker; and it holds a clone
/// of the place's lock, so a run aborted mid-step (a transfer ended with its
/// connection) releases the place only once the step has finished. No
/// write of an aborted run then lands in a partial after the next run has
/// locked the place and measured it. The work is spawned at the call,
/// before the future is first polled.
pub(crate) fn held_blocking<T: Send + 'static>(
    place: &Place,
    work: impl FnOnce() -> T + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    let held = place.clone();
    let task = tokio::task::spawn_blocking(move || {
        let out = work();
        drop(held);
        out
    });
    async move {
        task.await
            .map_err(|e| format!("a blocking step did not finish: {e}"))
    }
}

#[cfg(any(test, feature = "stand-ins"))]
type SlowWrites = Vec<(
    std::path::PathBuf,
    Duration,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
)>;

#[cfg(any(test, feature = "stand-ins"))]
static SLOW_WRITES: std::sync::Mutex<SlowWrites> = std::sync::Mutex::new(Vec::new());

/// **A test's lever**: every write of a partial into `into` (a transfer:
/// its cache's root) counts itself in `entered` and then sleeps `each` on
/// its blocking thread, before it writes.
#[cfg(any(test, feature = "stand-ins"))]
pub fn slow_writes_into(
    into: &Path,
    each: Duration,
    entered: std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    SLOW_WRITES
        .lock()
        .unwrap()
        .push((into.to_path_buf(), each, entered));
}

#[cfg(any(test, feature = "stand-ins"))]
fn slow_write(into: &Path) {
    let slow = SLOW_WRITES
        .lock()
        .unwrap()
        .iter()
        .find(|(at, _, _)| at == into)
        .map(|(_, each, entered)| (*each, entered.clone()));
    if let Some((each, entered)) = slow {
        entered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(each);
    }
}

/// **The place locked for one run**: an exclusive `flock` on the
/// directory's own descriptor, taken without waiting. Dropped, the
/// descriptor closes and the lock goes. **No component of the place's path
/// is followed through a link** (#276's review): the descriptor is the one
/// `dir_at::open_place` walked to, and every name in the place is reached
/// from it.
pub fn lock_place(into: &Path) -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd;
    let place = crate::link::dir_at::open_place(into)
        .map_err(|e| format!("--into {}: {e:#}", into.display()))?;
    // SAFETY: `flock` on a descriptor this function owns, open for the
    // call's length.
    if unsafe { libc::flock(place.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let e = std::io::Error::last_os_error();
        return Err(if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
            format!(
                "another pull runs into {}; nothing was read or written",
                into.display()
            )
        } else {
            format!("locking --into {}: {e}", into.display())
        });
    }
    Ok(place)
}

fn ordinal(n: u32) -> String {
    match n {
        1 => "first".to_owned(),
        2 => "second".to_owned(),
        3 => "third".to_owned(),
        4 => "fourth".to_owned(),
        5 => "fifth".to_owned(),
        6 => "sixth".to_owned(),
        n => format!("{n}th"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::client::Link;
    use crate::link::fake_server::FakeServer;
    use crate::link::frames::{DescribedFile, DescribedModel, Line, LineReader};
    use tokio::io::AsyncWriteExt;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
    pub(super) const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn file(path: &str, blob: &str, bytes: u64) -> DescribedFile {
        DescribedFile {
            path: path.to_owned(),
            blob: blob.to_owned(),
            bytes,
            sha256: Some(SHA.to_owned()),
        }
    }

    fn described(pull: &str, files: Vec<DescribedFile>) -> Described {
        let model = DescribedModel {
            repository: "org/m".to_owned(),
            commit: COMMIT.to_owned(),
            artifact: format!("models--org--m/snapshots/{COMMIT}/m.gguf"),
            files,
            pull: pull.to_owned(),
        };
        Described {
            agent: "karl".to_owned(),
            agent_id: "ag-0000000000000000".to_owned(),
            replacement: false,
            models: Some([("decoder".to_owned(), model)].into_iter().collect()),
            bytes: 0,
            laying: None,
            ssh_keys: Vec::new(),
        }
    }

    fn at(rest: &str) -> String {
        format!("models--org--m/snapshots/{COMMIT}/{rest}")
    }

    /// One pull's connection: its ask read, answered with `frame` and then
    /// `bytes`, and closed.
    pub(super) async fn answer(server: &FakeServer, frame: ToClient, bytes: &[u8]) {
        let (tcp, _) = server.listener.accept().await.unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(server.tls.clone());
        let (read, mut write) = tokio::io::split(acceptor.accept(tcp).await.unwrap());
        let mut reader = LineReader::new(read);
        assert!(matches!(reader.next().await, Line::Frame(_)), "no ask");
        let mut out = serde_json::to_vec(&frame).unwrap();
        out.push(b'\n');
        out.extend_from_slice(bytes);
        write.write_all(&out).await.unwrap();
        let _ = write.shutdown().await;
    }

    fn refusal(reason: Refusal) -> ToClient {
        ToClient::Refusal { reason }
    }

    /// One blob of `abc` fetched from `link` into a place of its own, at
    /// `pace`.
    pub(super) async fn fetch_abc(link: Link, pace: Pace) -> Fetched {
        let dir = crate::test_dir::tempdir().unwrap();
        let cache = Cache::under(dir.path());
        let place: Place = std::sync::Arc::new(lock_place(cache.root()).unwrap());
        let mut hasher = Hasher::new(3, false);
        hasher.update(b"abc");
        let blob = Blob {
            repository: RepoId::parse("org/m").unwrap(),
            name: SHA.to_owned(),
            bytes: 3,
            sha256: hasher.finish().0,
            paths: vec![Wanted {
                path: at("m.gguf"),
                commit: COMMIT.to_owned(),
                in_snapshot: "m.gguf".to_owned(),
                bytes: 3,
                sha256: String::new(),
            }],
        };
        let folder = Dir::of(&place)
            .unwrap()
            .walk(&blobs_rel(&cache, &blob).unwrap(), Make::Yes)
            .unwrap()
            .unwrap();
        fetch(
            &link,
            "karl",
            &cache,
            &place,
            &folder,
            &blob,
            (0, Hasher::new(3, false)),
            pace,
            &Source::Plain,
            None,
        )
        .await
    }

    /// A pace of two setbacks, its pauses a millisecond.
    pub(super) fn quick() -> Pace {
        Pace {
            backoff: Duration::from_millis(1),
            setbacks: 2,
            busy_pause: Duration::from_millis(1),
            busy_limit: Duration::from_secs(1),
            ..Pace::default()
        }
    }

    fn fault(fetched: Fetched) -> String {
        match fetched {
            Fetched::Fault(why, _) => why,
            _ => panic!("the fetch did not end in a fault"),
        }
    }

    /// **A busy console spends no setback** (Spec 8.3): more `busy` answers
    /// than the setbacks a file may take, then the bytes, place the blob.
    /// Another refusal that waits, `store_unavailable`, still spends one.
    ///
    /// Perturbation: take `busy` as a setback again, and the second one
    /// fails the pull.
    #[tokio::test]
    async fn a_busy_console_spends_no_setback() {
        let server = FakeServer::start().await;
        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let serving = async {
            for _ in 0..8 {
                answer(&server, refusal(Refusal::Busy), b"").await;
            }
            let serving = ToClient::Serving {
                blob: SHA.to_owned(),
                bytes: 3,
                offset: 0,
            };
            answer(&server, serving, b"abc").await;
            std::future::pending::<()>().await;
        };
        tokio::select! {
            fetched = fetch_abc(link, quick()) => match fetched {
                Fetched::Placed(3) => {}
                Fetched::Fault(why, _) => panic!("{why}"),
                _ => panic!("the blob was not placed"),
            },
            () = serving => unreachable!(),
        }

        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let serving = async {
            loop {
                answer(&server, refusal(Refusal::StoreUnavailable), b"").await;
            }
        };
        let why = tokio::select! {
            fetched = fetch_abc(link, quick()) => fault(fetched),
            () = serving => unreachable!(),
        };
        assert!(why.contains("the second setback"), "{why}");
    }

    /// **A busy console is waited on only so long**: five pauses of a
    /// millisecond fill a bound of five, and the sixth `busy` fails the
    /// pull, saying the console was busy.
    ///
    /// Perturbation: take `busy` as a setback again, and the second one
    /// fails the pull with the setbacks' words.
    #[tokio::test]
    async fn a_console_busy_past_the_bound_fails_the_pull() {
        let server = FakeServer::start().await;
        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let mut asks = 0;
        let serving = async {
            loop {
                answer(&server, refusal(Refusal::Busy), b"").await;
                asks += 1;
            }
        };
        let pace = Pace {
            busy_limit: Duration::from_millis(5),
            ..quick()
        };
        let why = tokio::select! {
            fetched = fetch_abc(link, pace) => fault(fetched),
            () = serving => unreachable!(),
        };
        assert!(why.contains("the console was busy the whole"), "{why}");
        assert_eq!(asks, 6, "{why}");
    }

    /// **A console that answered `busy` was reached**: a dial that fails
    /// after it is a setback, not the pull's `unreachable`.
    ///
    /// Perturbation: take a failed dial as unreachable whatever was waited
    /// on, and the first one ends the fetch as unreachable.
    #[tokio::test]
    async fn a_dial_that_fails_after_busy_is_a_setback() {
        let server = FakeServer::start().await;
        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let pace = Pace {
            busy_pause: Duration::from_millis(500),
            ..quick()
        };
        let serving = async move {
            answer(&server, refusal(Refusal::Busy), b"").await;
            drop(server);
        };
        let (fetched, ()) = tokio::join!(fetch_abc(link, pace), serving);
        let why = fault(fetched);
        assert!(why.contains("the second setback"), "{why}");
    }

    /// **A partial longer than its blob is never resumed** (Spec 8.3): a
    /// partial whose hash read more bytes than its blob holds, as one that
    /// grew between its length's check and its hash does, is a fault naming
    /// it; one that read its blob's bytes or fewer is resumed from them.
    /// The growth itself is not raced here: the check stands on the bytes
    /// the hash read, whatever the length read before.
    ///
    /// Perturbation: take the bytes read whatever they are, and the grown
    /// partial is resumed from past its blob's end.
    #[test]
    fn a_partial_that_grew_past_its_blob_is_refused() {
        let partial = Path::new("blobs/x.incomplete");
        let hasher = || Hasher::new(7, false);
        let seen = Seen {
            dev: 0,
            ino: 0,
            size: 0,
            mtime: (0, 0),
            ctime: (0, 0),
        };
        let err = match resumed(partial, 8, hasher(), 7, seen) {
            Err(e) => format!("{e:#}"),
            Ok(_) => panic!("a partial of 8 bytes was resumed for a blob of 7"),
        };
        assert!(
            err.contains("x.incomplete grew past its blob's 7 bytes"),
            "{err}"
        );
        assert!(matches!(
            resumed(partial, 7, hasher(), 7, seen),
            Ok(Found::Partial(7, _, _))
        ));
        assert!(matches!(
            resumed(partial, 3, hasher(), 7, seen),
            Ok(Found::Partial(3, _, _))
        ));
    }

    /// **A blob rewritten after its hash is not taken as verified**, whether
    /// its writer puts the modification time back or not, and its mode stays.
    ///
    /// Perturbation: drop the look before the mode's change, and both rows are
    /// answered.
    #[test]
    fn a_blob_rewritten_after_its_hash_gets_no_mode_and_no_memory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::test_dir::tempdir().unwrap();
        for put_back in [false, true] {
            let path = dir.path().join(format!("blob-{put_back}"));
            std::fs::write(&path, b"abc").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            let handle = std::fs::File::open(&path).unwrap();
            let verified = handle.metadata().unwrap();
            // Past the file system's timestamp step.
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(&path, b"xyz").unwrap();
            if put_back {
                let writer = std::fs::File::options().write(true).open(&path).unwrap();
                writer.set_modified(verified.modified().unwrap()).unwrap();
            }
            let why = readable(&handle, &verified).unwrap_err().to_string();
            assert!(why.contains("changed after its bytes were hashed"), "{why}");
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            // The control: the file as it now stands is answered, readable.
            let left = readable(&handle, &handle.metadata().unwrap()).unwrap();
            assert_eq!(left.permissions().mode() & 0o777, 0o644);
        }
    }

    /// **A found blob is remembered as its mode's change left it**: the
    /// change moves its change time, so an entry made before it would not be
    /// known and the blob would be hashed again.
    ///
    /// Perturbation: remember the blob as it was looked at before its mode
    /// was set, and it is not known.
    #[test]
    fn a_found_blob_is_remembered_as_its_mode_change_left_it() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::test_dir::tempdir().unwrap();
        let cache = Cache::under(dir.path()).with_modes();
        let mut hasher = Hasher::new(3, false);
        hasher.update(b"abc");
        let blob = Blob {
            repository: RepoId::parse("org/m").unwrap(),
            name: SHA.to_owned(),
            bytes: 3,
            sha256: hasher.finish().0,
            paths: Vec::new(),
        };
        let folder = Dir::of(&std::fs::File::open(cache.root()).unwrap())
            .unwrap()
            .walk(&blobs_rel(&cache, &blob).unwrap(), Make::Yes)
            .unwrap()
            .unwrap();
        let path = cache.blob(&blob.repository, &blob.name).unwrap();
        std::fs::write(&path, b"abc").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        // Past the file system's timestamp step.
        std::thread::sleep(Duration::from_millis(50));
        let mut memory = Verified::read(cache.root());
        assert!(matches!(
            found(&cache, Some(&folder), &blob, Some(&mut memory)),
            Ok(Found::Present(_))
        ));
        let now = std::fs::metadata(&path).unwrap();
        assert_eq!(now.permissions().mode() & 0o7777, 0o644);
        assert!(memory.knows(&path, &now, &blob.sha256));
    }

    /// **Step 1's checks refuse before any byte** (Spec 8.3): a path that
    /// is not its repository's snapshot path at its commit, or whose part
    /// in the snapshot holds `..`, `.`, an empty component or a control
    /// byte, a blob out of its shape and two paths naming one blob with
    /// different bytes are each a fault at the plan; a file without its
    /// SHA-256 or a pick not verified is `not_verified`, and no pick
    /// `not_picked`. Two paths of one blob plan one blob.
    ///
    /// Perturbation: drop the check of a path's part in its snapshot, and
    /// the `..` path is planned.
    #[test]
    fn a_path_out_of_its_snapshot_or_a_blob_out_of_its_shape_is_refused_at_the_plan() {
        let fault = |d: &Described| matches!(plan(d), Err(Unplanned::Fault(_)));
        let shared = described(
            "verified",
            vec![file(&at("a.gguf"), SHA, 7), file(&at("b.gguf"), SHA, 7)],
        );
        let blobs = plan(&shared).ok().expect("planned");
        assert_eq!(blobs.len(), 1, "one blob for its two paths");
        assert_eq!(blobs[0].paths.len(), 2);

        let other = "fedcba9876543210fedcba9876543210fedcba98";
        for path in [
            at("../m.gguf"),
            at("sub/../m.gguf"),
            at("./m.gguf"),
            at("sub//m.gguf"),
            at("m.gguf/"),
            at("m\u{1}.gguf"),
            format!("models--org--m/snapshots/{other}/m.gguf"),
            format!("models--org--x/snapshots/{COMMIT}/m.gguf"),
            format!("/models--org--m/snapshots/{COMMIT}/m.gguf"),
            "m.gguf".to_owned(),
        ] {
            assert!(
                fault(&described("verified", vec![file(&path, SHA, 7)])),
                "planned {path:?}"
            );
        }
        for blob in [&SHA.to_uppercase(), &SHA[1..], "../../etc", ""] {
            assert!(
                fault(&described("verified", vec![file(&at("m.gguf"), blob, 7)])),
                "planned the blob {blob:?}"
            );
        }
        assert!(fault(&described(
            "verified",
            vec![file(&at("a.gguf"), SHA, 7), file(&at("b.gguf"), SHA, 8)],
        )));

        let mut unhashed = file(&at("m.gguf"), SHA, 7);
        unhashed.sha256 = None;
        assert!(matches!(
            plan(&described("verified", vec![unhashed])),
            Err(Unplanned::NotVerified(_))
        ));
        assert!(matches!(
            plan(&described("running", vec![file(&at("m.gguf"), SHA, 7)])),
            Err(Unplanned::NotVerified(_))
        ));
        let mut none = described("verified", Vec::new());
        none.models = None;
        assert!(matches!(plan(&none), Err(Unplanned::NotPicked)));
    }
}

#[cfg(test)]
mod count_tests;
