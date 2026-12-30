//! **The store the folder is saved in** (`weaver-shell-con-Spec` section 11):
//! each content once under its own SHA-256 in `files/`, and each list under
//! the SHA-256 of its bytes in `lists/`. A save cut short leaves contents that
//! no list names, and never a list that names a content that is not there.
//!
//! **No program runs while the folder is saved or laid**, so nothing moves
//! beneath the walk. The folder is what the agent's programs wrote: every path
//! in it is opened beneath its descriptor with no link followed.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString, OsStr};
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::time::Instant;

use nix::dir::Dir;
use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, OpenHow, ResolveFlag, openat, openat2, readlinkat, renameat};
use nix::libc;
use nix::sys::stat::{
    FchmodatFlags, FileStat, Mode, SFlag, UtimensatFlags, fchmod, fchmodat, fstat, fstatat,
    futimens, mkdirat, utimensat,
};
use nix::sys::statvfs::fstatvfs;
use nix::sys::time::TimeSpec;
use nix::unistd::{UnlinkatFlags, fsync, symlinkat, syncfs, unlinkat};
use sha2::{Digest, Sha256};

use crate::list::{self, Entry, Sha};

/// What the store leaves free of its drive, so that the state member's own save
/// point always finds room.
pub const DRIVE_LEFT: u64 = 2 << 30;
/// The longest list, which bounds what a save and a lay hold in memory.
const LIST_MOST: u64 = 256 << 20;
/// The longest path beneath the folder that one call opens.
const PATH_MOST: usize = 4095;
/// A block of this size that is all zero is left as a hole.
const BLOCK: usize = 4096;
/// The largest piece one read takes, the clock read before each. A multiple of
/// `BLOCK`, so that each block of a file is judged whole.
const PIECE: usize = 32 * BLOCK;
const DETAIL_MOST: usize = 300;

/// The word of a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    StoreFull,
    StoreFailed,
    ListMissing,
    ListDamaged,
    FolderFull,
    TimeOut,
}

impl Word {
    pub fn as_str(self) -> &'static str {
        match self {
            Word::StoreFull => "store_full",
            Word::StoreFailed => "store_failed",
            Word::ListMissing => "list_missing",
            Word::ListDamaged => "list_damaged",
            Word::FolderFull => "folder_full",
            Word::TimeOut => "time_out",
        }
    }
}

/// A word and a detail in printable ASCII of at most 300 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub word: Word,
    pub detail: String,
}

impl Failure {
    fn new(word: Word, detail: impl AsRef<str>) -> Failure {
        let mut text = String::new();
        for &byte in detail.as_ref().as_bytes() {
            if byte == b' ' || byte.is_ascii_graphic() {
                text.push(char::from(byte));
            } else {
                text.push_str(&format!("%{byte:02X}"));
            }
        }
        text.truncate(DETAIL_MOST);
        Failure { word, detail: text }
    }
}

/// What one save wrote a list of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub list: Sha,
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

/// What one lay put in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laid {
    pub files: u64,
    pub bytes: u64,
}

/// What is told of the store, in bytes. `room` is what one more save may add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub list: Option<Sha>,
    pub folder: u64,
    pub store: u64,
    pub limit: u64,
    pub room: u64,
}

/// What one save has made in the store, so that a failed one takes it back.
#[derive(Default)]
struct Pending {
    /// The copies that still have names of their own, by their content.
    copies: BTreeMap<Sha, (String, u64)>,
    /// The sum and the set of those copies' sizes.
    bytes: u64,
    sizes: BTreeSet<u64>,
    /// The contents this save gave a name that was not there before.
    contents: Vec<Sha>,
    /// The list's copy, and then the list, where this save wrote it.
    list: Option<String>,
}

/// What the walk has read, and what it has still to do.
struct Found {
    entries: Vec<Entry>,
    skipped: u64,
    /// The length of the list's text so far.
    text: u64,
    work: Vec<Work>,
}

/// One step of the walk. The stack stands in place of recursion, since a
/// program can make folders deeper than the program's stack.
enum Work {
    Visit(Vec<u8>, u32),
    /// Give a folder its own mode back, once all beneath it has been read.
    Restore(Vec<u8>, u32),
}

/// The open store folder, held for shell-con's life.
pub struct Store {
    root: OwnedFd,
    files: OwnedFd,
    lists: OwnedFd,
    limit: u64,
    /// The sum of the sizes of the files in both folders.
    held: u64,
    /// Every size a content of `files/` has. A content of another size is new
    /// and is copied while it is first read.
    sizes: BTreeSet<u64>,
    /// The list saved or laid last.
    last: Option<Sha>,
    /// Every list saved or laid since `open`.
    used: BTreeSet<Sha>,
    copies: u64,
    drive_left: u64,
    list_most: u64,
}

impl Store {
    /// Open the store in `folder`, make `files/` and `lists/` where they are
    /// not there, remove what a cut save left, and count what is held.
    pub fn open(folder: &OwnedFd, limit: u64) -> Result<Store, Failure> {
        Store::open_with(folder, limit, DRIVE_LEFT)
    }

    fn open_with(folder: &OwnedFd, limit: u64, drive_left: u64) -> Result<Store, Failure> {
        let root = reading(folder, ".").map_err(store("the store"))?;
        let mut made = Vec::new();
        for name in ["files", "lists"] {
            let new = match mkdirat(&root, name, Mode::S_IRWXU) {
                Ok(()) => true,
                Err(Errno::EEXIST) => false,
                Err(errno) => return Err(store(name)(errno)),
            };
            let fd = reading(&root, name).map_err(store(name))?;
            if new {
                fchmod(&fd, Mode::S_IRWXU).map_err(store(name))?;
            }
            made.push(fd);
        }
        fsync(&root).map_err(store("the store"))?;
        let lists = made.pop().expect("two folders were opened");
        let files = made.pop().expect("two folders were opened");
        let mut opened = Store {
            root,
            files,
            lists,
            limit,
            held: 0,
            sizes: BTreeSet::new(),
            last: None,
            used: BTreeSet::new(),
            copies: 0,
            drive_left,
            list_most: LIST_MOST,
        };
        for (folder, contents) in [(&opened.files, true), (&opened.lists, false)] {
            for name in names(folder).map_err(store("the store's listing"))? {
                if Sha::parse(name.to_bytes()).is_none() {
                    unlinkat(folder, name.as_c_str(), UnlinkatFlags::NoRemoveDir)
                        .map_err(store("a cut save's copy"))?;
                    continue;
                }
                let size = size_of(folder, name.as_c_str()).map_err(store("the count"))?;
                let size = size.unwrap_or(0);
                opened.held = opened.held.saturating_add(size);
                if contents {
                    opened.sizes.insert(size);
                }
            }
        }
        Ok(opened)
    }

    pub fn facts(&self, folder_bytes: u64) -> Facts {
        let free = self.free().unwrap_or(0);
        Facts {
            list: self.last,
            folder: folder_bytes,
            store: self.held,
            limit: self.limit,
            room: self
                .limit
                .saturating_sub(self.held)
                .min(free.saturating_sub(self.drive_left)),
        }
    }

    // -------------------------------------------------------- the save

    /// **Save the folder** (`weaver-shell-con-Spec` section 11). On any failure
    /// the store holds what it held.
    pub fn save(&mut self, folder: &OwnedFd, deadline: Instant) -> Result<Saved, Failure> {
        let mut pending = Pending::default();
        let saved = self.save_into(folder, deadline, &mut pending);
        match &saved {
            Ok(saved) => {
                self.last = Some(saved.list);
                self.used.insert(saved.list);
            }
            Err(_) => self.take_back(&pending),
        }
        saved
    }

    fn save_into(
        &mut self,
        folder: &OwnedFd,
        deadline: Instant,
        pending: &mut Pending,
    ) -> Result<Saved, Failure> {
        // Opened before the first write, so that `syncfs` reports a fault of
        // any write made after it.
        let drive = reading(&self.root, ".").map_err(store("the store"))?;
        let Found {
            entries, skipped, ..
        } = self.walk(folder, deadline, pending)?;
        step();
        if !pending.copies.is_empty() {
            syncfs(&drive).map_err(store("syncfs"))?;
            step();
        }
        while let Some((sha, (name, size))) = pending.copies.pop_first() {
            clock(deadline)?;
            let to = sha.to_string();
            let replaced = size_of(&self.files, to.as_str()).map_err(store("a content"))?;
            if let Err(errno) = renameat(&self.files, name.as_str(), &self.files, to.as_str()) {
                // Back, so that it is taken back with the others.
                pending.copies.insert(sha, (name, size));
                return Err(store("a content's name")(errno));
            }
            pending.bytes -= size;
            self.held = self.held.saturating_sub(replaced.unwrap_or(0)) + size;
            self.sizes.insert(size);
            // One that took the place of a damaged content stays: an earlier
            // list names it.
            if replaced.is_none() {
                pending.contents.push(sha);
            }
            step();
        }
        // Even where nothing was renamed: a save that was killed may have left
        // names that are not on the drive yet.
        fsync(&self.files).map_err(store("files/"))?;
        step();

        let text = list::write(&entries);
        let sha = Sha::of(text.as_bytes());
        self.put_list(sha, text.as_bytes(), pending)?;
        fsync(&self.lists).map_err(store("lists/"))?;
        step();

        let mut saved = Saved {
            list: sha,
            files: 0,
            bytes: 0,
            skipped,
        };
        for entry in &entries {
            if let Entry::File { bytes, .. } = entry {
                saved.files += 1;
                saved.bytes = saved.bytes.saturating_add(*bytes);
            }
        }
        Ok(saved)
    }

    fn put_list(&mut self, sha: Sha, text: &[u8], pending: &mut Pending) -> Result<(), Failure> {
        let to = sha.to_string();
        if size_of(&self.lists, to.as_str())
            .map_err(store("a list"))?
            .is_some()
        {
            return Ok(());
        }
        let size = text.len() as u64;
        self.count(pending.bytes, size, size)?;
        let name = self.copy_name();
        let file = create(&self.lists, name.as_str()).map_err(store("the list's copy"))?;
        pending.list = Some(name.clone());
        file.write_all_at(text, 0)
            .map_err(|error| store("the list's copy")(errno_of(&error)))?;
        step();
        file.sync_all()
            .map_err(|error| store("the list's copy")(errno_of(&error)))?;
        step();
        renameat(&self.lists, name.as_str(), &self.lists, to.as_str())
            .map_err(store("the list's name"))?;
        self.held += size;
        pending.list = Some(to);
        step();
        Ok(())
    }

    /// Remove what a failed save made. The list goes first and is synced, so
    /// that no list ever names a content that is gone.
    fn take_back(&mut self, pending: &Pending) {
        if let Some(name) = &pending.list {
            let named = Sha::parse(name.as_bytes()).is_some();
            let size = size_of(&self.lists, name.as_str()).ok().flatten();
            let gone = unlinkat(&self.lists, name.as_str(), UnlinkatFlags::NoRemoveDir).is_ok();
            if named && gone {
                self.held = self.held.saturating_sub(size.unwrap_or(0));
            }
            // Where the list stands, or may come back, its contents stay.
            let synced = fsync(&self.lists).is_ok();
            if named && !(gone && synced) {
                return;
            }
        }
        for (name, _) in pending.copies.values() {
            let _ = unlinkat(&self.files, name.as_str(), UnlinkatFlags::NoRemoveDir);
        }
        for sha in &pending.contents {
            let name = sha.to_string();
            let size = size_of(&self.files, name.as_str()).ok().flatten();
            if unlinkat(&self.files, name.as_str(), UnlinkatFlags::NoRemoveDir).is_ok() {
                self.held = self.held.saturating_sub(size.unwrap_or(0));
            }
        }
    }

    /// Read the whole folder, copying each content that is new.
    fn walk(
        &mut self,
        folder: &OwnedFd,
        deadline: Instant,
        pending: &mut Pending,
    ) -> Result<Found, Failure> {
        let mode = fstat(folder).map_err(store("the folder"))?.st_mode & 0o7777;
        let mut found = Found {
            entries: Vec::new(),
            skipped: 0,
            text: list::HEAD.len() as u64,
            work: vec![Work::Visit(Vec::new(), mode)],
        };
        let mut outcome = Ok(());
        while let Some(next) = found.work.pop() {
            match next {
                Work::Restore(path, mode) => {
                    let restored = set_mode(folder, &path, mode).map_err(store("a folder's mode"));
                    outcome = outcome.and(restored);
                }
                // After a failure only the modes are left to do.
                Work::Visit(..) if outcome.is_err() => {}
                Work::Visit(path, mode) => {
                    outcome = self.visit(folder, &path, mode, deadline, pending, &mut found);
                }
            }
        }
        outcome.map(|()| found)
    }

    /// Read one folder's names, and leave each folder among them on the stack.
    fn visit(
        &mut self,
        folder: &OwnedFd,
        path: &[u8],
        mode: u32,
        deadline: Instant,
        pending: &mut Pending,
        found: &mut Found,
    ) -> Result<(), Failure> {
        // Listing takes read, and opening what is in it takes search. The mode
        // comes back once all beneath has been read.
        if mode & 0o500 != 0o500 {
            set_mode(folder, path, mode | 0o500).map_err(store("a folder's mode"))?;
            found.work.push(Work::Restore(path.to_vec(), mode));
        }
        let dir = if path.is_empty() {
            reading(folder, ".")
        } else {
            beneath(folder, path, OFlag::O_RDONLY | OFlag::O_DIRECTORY)
        }
        .map_err(store("a folder"))?;
        for name in names(&dir).map_err(store("a folder's listing"))? {
            clock(deadline)?;
            let mut child = path.to_vec();
            if !child.is_empty() {
                child.push(b'/');
            }
            child.extend_from_slice(name.to_bytes());
            if child.len() > PATH_MOST {
                return Err(Failure::new(
                    Word::StoreFailed,
                    format!("a path is too long: {}", list::escape(&child[..80])),
                ));
            }
            self.entry(folder, &dir, &name, child, deadline, pending, found)?;
        }
        Ok(())
    }

    /// The entry of one name. A FIFO, a socket and a device are counted and
    /// left out.
    #[allow(clippy::too_many_arguments)]
    fn entry(
        &mut self,
        folder: &OwnedFd,
        dir: &OwnedFd,
        name: &CStr,
        path: Vec<u8>,
        deadline: Instant,
        pending: &mut Pending,
        found: &mut Found,
    ) -> Result<(), Failure> {
        let stat = fstatat(dir, name, AtFlags::AT_SYMLINK_NOFOLLOW).map_err(store("a name"))?;
        let time = i128::from(stat.st_mtime) * 1_000_000_000 + i128::from(stat.st_mtime_nsec);
        let mode = stat.st_mode & 0o7777;
        let entry = match kind(&stat) {
            SFlag::S_IFDIR => {
                found.work.push(Work::Visit(path.clone(), mode));
                Entry::Folder {
                    path,
                    mode: mode & 0o777,
                    time,
                }
            }
            SFlag::S_IFLNK => {
                let target = readlinkat(dir, name).map_err(store("a link"))?;
                Entry::Link {
                    path,
                    target: target.into_encoded_bytes(),
                    time,
                }
            }
            SFlag::S_IFREG => {
                let file = open_file(folder, &path, mode).map_err(store("a file"))?;
                let (sha, bytes) = self.content(&file, stat.st_size as u64, deadline, pending)?;
                Entry::File {
                    path,
                    sha,
                    mode: mode & 0o777,
                    bytes,
                    time,
                }
            }
            _ => {
                found.skipped += 1;
                return Ok(());
            }
        };
        found.text += list::line(&entry).len() as u64;
        if found.text > self.list_most {
            return Err(Failure::new(
                Word::StoreFull,
                "the folder holds too many names",
            ));
        }
        found.entries.push(entry);
        Ok(())
    }

    /// One file's SHA and length, with its copy made where the store does not
    /// hold it.
    fn content(
        &mut self,
        file: &File,
        size: u64,
        deadline: Instant,
        pending: &mut Pending,
    ) -> Result<(Sha, u64), Failure> {
        // Only a content of a size that is held can be held, so any other is
        // read once, into its copy.
        if self.sizes.contains(&size) || pending.sizes.contains(&size) {
            let (sha, length) = pieces(file, deadline, store("a file"), |_, _| Ok(()))?;
            if pending.copies.contains_key(&sha) || self.holds(sha, length)? {
                return Ok((sha, length));
            }
        }
        let name = self.copy_name();
        let copy = create(&self.files, name.as_str()).map_err(store("a copy"))?;
        let copied = pieces(file, deadline, store("a file"), |piece, at| {
            let end = at + piece.len() as u64;
            self.count(pending.bytes, end, written(piece))?;
            write_sparse(&copy, piece, at).map_err(store("a copy"))
        })
        .and_then(|(sha, length)| {
            copy.set_len(length)
                .map_err(|error| store("a copy")(errno_of(&error)))?;
            Ok((sha, length))
        });
        match copied {
            Ok((sha, length)) => {
                pending.copies.insert(sha, (name, length));
                pending.bytes += length;
                pending.sizes.insert(length);
                step();
            }
            Err(_) => {
                let _ = unlinkat(&self.files, name.as_str(), UnlinkatFlags::NoRemoveDir);
            }
        }
        copied
    }

    fn holds(&self, sha: Sha, length: u64) -> Result<bool, Failure> {
        let size = size_of(&self.files, sha.to_string().as_str()).map_err(store("a content"))?;
        Ok(size == Some(length))
    }

    /// The judgment before a write: `new` bytes of the store's count beside
    /// what is held and pending, and `write` bytes of the drive.
    fn count(&self, pending: u64, new: u64, write: u64) -> Result<(), Failure> {
        if self.held.saturating_add(pending).saturating_add(new) > self.limit {
            return Err(Failure::new(Word::StoreFull, "the store is at its limit"));
        }
        let free = self.free().map_err(store("the drive's free bytes"))?;
        if free < self.drive_left.saturating_add(write) {
            return Err(Failure::new(Word::StoreFull, "the drive is nearly full"));
        }
        Ok(())
    }

    fn free(&self) -> Result<u64, Errno> {
        let drive = fstatvfs(&self.root)?;
        Ok((drive.blocks_available() as u64).saturating_mul(drive.fragment_size() as u64))
    }

    fn copy_name(&mut self) -> String {
        self.copies += 1;
        format!(".new-{}", self.copies)
    }

    // -------------------------------------------------------- the lay

    /// **Lay the list `sha` into `folder`, which is empty.** Each content is
    /// checked against its SHA while it is copied. A failed lay leaves what it
    /// had made.
    pub fn lay(&mut self, folder: &OwnedFd, sha: Sha, deadline: Instant) -> Result<Laid, Failure> {
        let entries = self.read_list(sha)?;
        let mut laid = Laid { files: 0, bytes: 0 };
        let mut parent: Option<(Vec<u8>, OwnedFd)> = None;
        for entry in &entries {
            clock(deadline)?;
            let path = entry.path();
            let fault = folder_fault(path);
            let (dir, name) = parent_of(folder, &mut parent, path).map_err(&fault)?;
            match entry {
                Entry::Folder { .. } => {
                    mkdirat(dir, name, Mode::S_IRWXU).map_err(&fault)?;
                }
                Entry::Link { target, time, .. } => {
                    symlinkat(OsStr::from_bytes(target), dir, name).map_err(&fault)?;
                    utimensat(
                        dir,
                        name,
                        &TimeSpec::UTIME_OMIT,
                        &timespec(*time),
                        UtimensatFlags::NoFollowSymlink,
                    )
                    .map_err(&fault)?;
                }
                Entry::File {
                    sha,
                    mode,
                    bytes,
                    time,
                    ..
                } => {
                    let damaged = |why: &str| {
                        Failure::new(Word::ListDamaged, format!("{why}: {}", list::escape(path)))
                    };
                    let content = reading_file(&self.files, sha.to_string().as_str())
                        .map_err(|_| damaged("its content does not open"))?;
                    let file = create(dir, name).map_err(&fault)?;
                    let read = |_| damaged("its content does not read");
                    let found = pieces(&content, deadline, read, |piece, at| {
                        write_sparse(&file, piece, at).map_err(&fault)
                    })?;
                    if found != (*sha, *bytes) {
                        return Err(damaged("its content has another SHA or size"));
                    }
                    file.set_len(*bytes)
                        .map_err(|error| fault(errno_of(&error)))?;
                    fchmod(&file, Mode::from_bits_truncate(*mode)).map_err(&fault)?;
                    futimens(&file, &TimeSpec::UTIME_OMIT, &timespec(*time)).map_err(&fault)?;
                    laid.files += 1;
                    laid.bytes = laid.bytes.saturating_add(*bytes);
                }
            }
        }
        // The folders last, the deepest first: a mode may close a folder, and
        // each name made in one changes its time.
        for entry in entries.iter().rev() {
            let Entry::Folder { path, mode, time } = entry else {
                continue;
            };
            clock(deadline)?;
            let fault = folder_fault(path);
            let (dir, name) = parent_of(folder, &mut parent, path).map_err(&fault)?;
            fchmodat(
                dir,
                name,
                Mode::from_bits_truncate(*mode),
                FchmodatFlags::FollowSymlink,
            )
            .map_err(&fault)?;
            utimensat(
                dir,
                name,
                &TimeSpec::UTIME_OMIT,
                &timespec(*time),
                UtimensatFlags::NoFollowSymlink,
            )
            .map_err(&fault)?;
        }
        self.last = Some(sha);
        self.used.insert(sha);
        Ok(laid)
    }

    /// A list's entries, its bytes checked against its name.
    fn read_list(&self, sha: Sha) -> Result<Vec<Entry>, Failure> {
        let damaged = |why: &str| Failure::new(Word::ListDamaged, format!("{why}: list {sha}"));
        let file = reading_file(&self.lists, sha.to_string().as_str()).map_err(|errno| {
            if errno == Errno::ENOENT {
                Failure::new(Word::ListMissing, format!("list {sha}"))
            } else {
                damaged("it does not open")
            }
        })?;
        let mut text = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(&file, self.list_most + 1),
            &mut text,
        )
        .map_err(|_| damaged("it does not read"))?;
        if text.len() as u64 > self.list_most {
            return Err(damaged("it is too long"));
        }
        if Sha::of(&text) != sha {
            return Err(damaged("its bytes have another SHA"));
        }
        list::parse(&text).map_err(|why| damaged(&why))
    }

    // -------------------------------------------------------- the removal

    /// **Remove each list that is neither in `keep` nor saved or laid since
    /// `open`, then each content no list left names.** Where a list that stays
    /// does not read or parse, nothing is removed, since nobody knows what it
    /// names. **Where no list goes, nothing is read**, unless `leftovers` asks
    /// for the contents that a save cut short left: each list that stays costs
    /// a read. Past `deadline` it stops, and what is left goes another time.
    pub fn tidy(
        &mut self,
        keep: &BTreeSet<Sha>,
        leftovers: bool,
        deadline: Instant,
    ) -> Result<(), String> {
        let fault = |what: &str, errno: Errno| format!("the tidying: {what}: {errno}");
        let (mut staying, mut going) = (Vec::new(), Vec::new());
        for name in names(&self.lists).map_err(|errno| fault("lists/", errno))? {
            let Some(sha) = Sha::parse(name.to_bytes()) else {
                continue;
            };
            if keep.contains(&sha) || self.used.contains(&sha) {
                staying.push(sha);
            } else {
                going.push(name);
            }
        }
        if going.is_empty() && !leftovers {
            return Ok(());
        }
        let mut named = BTreeSet::new();
        for sha in staying {
            clock(deadline)
                .map_err(|_| "the tidying removed nothing: its time is over".to_string())?;
            let entries = self
                .read_list(sha)
                .map_err(|failure| format!("the tidying removed nothing: {}", failure.detail))?;
            for entry in entries {
                if let Entry::File { sha, .. } = entry {
                    named.insert(sha);
                }
            }
        }
        for name in going {
            self.remove(false, &name)
                .map_err(|errno| fault("a list", errno))?;
        }
        // Before any content goes, so that a list cannot come back without
        // what it names.
        fsync(&self.lists).map_err(|errno| fault("lists/", errno))?;
        let mut sizes = BTreeSet::new();
        for name in names(&self.files).map_err(|errno| fault("files/", errno))? {
            clock(deadline).map_err(|_| "the tidying stopped: its time is over".to_string())?;
            match Sha::parse(name.to_bytes()) {
                Some(sha) if !named.contains(&sha) => {
                    self.remove(true, &name)
                        .map_err(|errno| fault("a content", errno))?;
                }
                Some(_) => {
                    let size = size_of(&self.files, name.as_c_str())
                        .map_err(|errno| fault("a content", errno))?;
                    sizes.extend(size);
                }
                None => {}
            }
        }
        self.sizes = sizes;
        fsync(&self.files).map_err(|errno| fault("files/", errno))
    }

    fn remove(&mut self, content: bool, name: &CString) -> Result<(), Errno> {
        let folder = if content { &self.files } else { &self.lists };
        let size = size_of(folder, name.as_c_str())?.unwrap_or(0);
        unlinkat(folder, name.as_c_str(), UnlinkatFlags::NoRemoveDir)?;
        self.held = self.held.saturating_sub(size);
        Ok(())
    }
}

// ------------------------------------------------------------ the calls

/// A fault of the store, or of the folder while it is saved.
fn store(what: &'static str) -> impl Fn(Errno) -> Failure {
    move |errno| {
        let word = match errno {
            Errno::ENOSPC | Errno::EDQUOT => Word::StoreFull,
            _ => Word::StoreFailed,
        };
        Failure::new(word, format!("{what}: {errno}"))
    }
}

/// A fault of the folder while it is laid.
fn folder_fault(path: &[u8]) -> impl Fn(Errno) -> Failure {
    move |errno| {
        let word = match errno {
            Errno::ENOSPC | Errno::EDQUOT => Word::FolderFull,
            // A name no folder can hold was never saved from one.
            Errno::ENAMETOOLONG => Word::ListDamaged,
            _ => Word::StoreFailed,
        };
        Failure::new(word, format!("{errno}: {}", list::escape(path)))
    }
}

fn errno_of(error: &std::io::Error) -> Errno {
    Errno::from_raw(error.raw_os_error().unwrap_or(libc::EIO))
}

fn clock(deadline: Instant) -> Result<(), Failure> {
    if Instant::now() >= deadline {
        return Err(Failure::new(Word::TimeOut, "the time given is over"));
    }
    Ok(())
}

fn kind(stat: &FileStat) -> SFlag {
    SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT
}

/// A folder of the store's own, or the one in hand, open for reading.
fn reading(dir: &OwnedFd, name: &str) -> Result<OwnedFd, Errno> {
    openat(
        dir,
        name,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
}

fn reading_file(dir: &OwnedFd, name: &str) -> Result<File, Errno> {
    openat(
        dir,
        name,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
}

/// A new file of mode `0600`, never one that stands already.
fn create<P: ?Sized + nix::NixPath>(dir: &OwnedFd, name: &P) -> Result<File, Errno> {
    let file = openat(
        dir,
        name,
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::S_IRUSR | Mode::S_IWUSR,
    )?;
    fchmod(&file, Mode::S_IRUSR | Mode::S_IWUSR)?;
    Ok(File::from(file))
}

/// Open the whole path beneath the folder, with no link followed.
fn beneath(folder: &OwnedFd, path: &[u8], flags: OFlag) -> Result<OwnedFd, Errno> {
    let how = OpenHow::new().flags(flags | OFlag::O_CLOEXEC).resolve(
        ResolveFlag::RESOLVE_BENEATH
            | ResolveFlag::RESOLVE_NO_SYMLINKS
            | ResolveFlag::RESOLVE_NO_MAGICLINKS,
    );
    openat2(folder, OsStr::from_bytes(path), how)
}

/// The parent of `path` beneath the folder, and its last name. The last parent
/// opened is kept, since a list's neighbours mostly share one.
fn parent_of<'a, 'p>(
    folder: &'a OwnedFd,
    kept: &'a mut Option<(Vec<u8>, OwnedFd)>,
    path: &'p [u8],
) -> Result<(&'a OwnedFd, &'p OsStr), Errno> {
    let Some(slash) = path.iter().rposition(|&byte| byte == b'/') else {
        return Ok((folder, OsStr::from_bytes(path)));
    };
    let (parent, name) = (&path[..slash], &path[slash + 1..]);
    if kept.as_ref().is_none_or(|(held, _)| held != parent) {
        let fd = beneath(folder, parent, OFlag::O_PATH | OFlag::O_DIRECTORY)?;
        *kept = Some((parent.to_vec(), fd));
    }
    let (_, fd) = kept.as_ref().expect("a parent was just kept");
    Ok((fd, OsStr::from_bytes(name)))
}

/// Set the mode of what stands at `path` beneath the folder, the folder itself
/// for the empty path. The mode goes through a descriptor, so it reaches a
/// folder that its owner can neither read nor search.
fn set_mode(folder: &OwnedFd, path: &[u8], mode: u32) -> Result<(), Errno> {
    let opened;
    let fd = if path.is_empty() {
        folder
    } else {
        opened = beneath(folder, path, OFlag::O_PATH | OFlag::O_NOFOLLOW)?;
        &opened
    };
    // SAFETY: the descriptor is open and the path is an empty C string.
    let set = unsafe {
        libc::syscall(
            libc::SYS_fchmodat2,
            fd.as_raw_fd(),
            c"".as_ptr(),
            mode as libc::mode_t,
            libc::AT_EMPTY_PATH,
        )
    };
    Errno::result(set).map(drop)
}

/// A file of the folder open for reading, its owner's read bit given for the
/// open alone where the mode lacks it.
fn open_file(folder: &OwnedFd, path: &[u8], mode: u32) -> Result<File, Errno> {
    let closed = mode & 0o400 == 0;
    if closed {
        set_mode(folder, path, mode | 0o400)?;
    }
    let opened = beneath(
        folder,
        path,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
    );
    if closed {
        set_mode(folder, path, mode)?;
    }
    opened.map(File::from)
}

/// Every name in a folder but `.` and `..`, read whole before any is used.
fn names(dir: &OwnedFd) -> Result<Vec<CString>, Errno> {
    let mut listing = Dir::from_fd(reading(dir, ".")?)?;
    let mut names = Vec::new();
    for entry in listing.iter() {
        let entry = entry?;
        let name = entry.file_name();
        if name != c"." && name != c".." {
            names.push(name.to_owned());
        }
    }
    Ok(names)
}

/// The size of a name in one of the store's folders, `None` where nothing
/// stands there.
fn size_of<P: ?Sized + nix::NixPath>(dir: &OwnedFd, name: &P) -> Result<Option<u64>, Errno> {
    match fstatat(dir, name, AtFlags::AT_SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(stat.st_size as u64)),
        Err(Errno::ENOENT) => Ok(None),
        Err(errno) => Err(errno),
    }
}

/// Read a file from its start in pieces, the clock read before each, handing
/// each to `piece` with its place, and answer with the SHA and the length.
fn pieces(
    file: &File,
    deadline: Instant,
    fault: impl Fn(Errno) -> Failure,
    mut piece: impl FnMut(&[u8], u64) -> Result<(), Failure>,
) -> Result<(Sha, u64), Failure> {
    let mut buffer = vec![0; PIECE];
    let mut sha = Sha256::new();
    let mut at = 0;
    loop {
        clock(deadline)?;
        // Filled whole, so that each piece begins on a block's edge.
        let mut have = 0;
        while have < PIECE {
            match file.read_at(&mut buffer[have..], at + have as u64) {
                Ok(0) => break,
                Ok(read) => have += read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(fault(errno_of(&error))),
            }
        }
        if have == 0 {
            return Ok((Sha(sha.finalize().into()), at));
        }
        sha.update(&buffer[..have]);
        piece(&buffer[..have], at)?;
        at += have as u64;
    }
}

fn zero(block: &[u8]) -> bool {
    block.iter().all(|&byte| byte == 0)
}

/// The bytes of a piece that `write_sparse` writes.
fn written(piece: &[u8]) -> u64 {
    piece
        .chunks(BLOCK)
        .filter(|block| !zero(block))
        .map(|block| block.len() as u64)
        .sum()
}

/// Write a piece at its place, each block that is all zero left out. The file
/// is given its size after the last piece.
fn write_sparse(file: &File, piece: &[u8], at: u64) -> Result<(), Errno> {
    let mut start = None;
    let mut end = 0;
    let write = |from: usize, to: usize| {
        file.write_all_at(&piece[from..to], at + from as u64)
            .map_err(|error| errno_of(&error))
    };
    for block in piece.chunks(BLOCK) {
        if zero(block) {
            if let Some(from) = start.take() {
                write(from, end)?;
            }
        } else {
            start.get_or_insert(end);
        }
        end += block.len();
    }
    match start {
        Some(from) => write(from, end),
        None => Ok(()),
    }
}

fn timespec(time: i128) -> TimeSpec {
    TimeSpec::new(
        time.div_euclid(1_000_000_000) as libc::time_t,
        time.rem_euclid(1_000_000_000) as _,
    )
}

/// Between the steps of a save, where a test ends the process.
#[cfg(test)]
use tests::step;
#[cfg(not(test))]
fn step() {}

#[cfg(test)]
mod tests;
