//! **The picture of the folder and what changed in it**
//! (`weaver-shell-con-Spec` section 13): each entry's kind, mode, size and the
//! SHA of a file's content or of a link's target. It is made at the lay from
//! the list, and made anew after each call. A new time alone is no change.
//!
//! **A program's call reads every file again**, since neither a time nor a
//! size shows every change. A `write_file` looks at its one path and the
//! folders on the way to it, since nothing else ran.

use std::collections::{BTreeMap, BTreeSet};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, readlinkat};
use nix::sys::stat::{FileStat, SFlag, fstatat};

use crate::list::{self, Entry, Sha};
use crate::store::{Failure, PIECE, Word, pieces};
use crate::walk::{self, Met, beneath, open_file, reading};

/// **The comparison's time, its own**, after the kill and the emptying.
pub const COMPARE: Duration = Duration::from_secs(10);
/// **The same at an unload.** The coordinator loop waits 10 seconds for a call
/// it interrupted (`weaver-types`' `LOWER_BOUND_MS`). Past them the call is
/// closed as killed, and where a force interrupted it the gate is closed too,
/// and with no gate no save point is taken.
pub const COMPARE_AT_UNLOAD: Duration = Duration::from_secs(3);
/// The part of the time that is kept for the walk once no more files are read,
/// so that the names behind a file not reached are still seen.
const WALK_PART: u32 = 5;
/// How often the caller is let in while the folder is compared.
const BETWEEN: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    Link,
    Other,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Link => "link",
            Kind::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Made,
    Changed,
    Removed,
}

impl What {
    pub fn word(self) -> &'static str {
        match self {
            What::Made => "made",
            What::Changed => "changed",
            What::Removed => "removed",
        }
    }
}

/// One entry of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Item {
    kind: Kind,
    /// Zero for a link, whose mode says nothing.
    mode: u32,
    /// A file's size.
    bytes: Option<u64>,
    /// A file's content, or a link's target.
    sha: Option<Sha>,
}

/// One entry that changed. A removed one carries the kind it had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: Vec<u8>,
    pub kind: Kind,
    pub what: What,
    pub bytes: Option<u64>,
    pub before: Option<Sha>,
    pub after: Option<Sha>,
}

/// What one comparison found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// In the order of their paths, as a list orders them.
    pub list: Vec<Change>,
    /// How many files were not reached. Each keeps its old picture, so a
    /// change in one shows in a later comparison.
    pub unread: u64,
    /// Why the walk did not reach every name, where it did not.
    pub cut: Option<String>,
}

/// When a comparison stops reading files, and when it stops altogether.
#[derive(Debug, Clone, Copy)]
pub struct Clocks {
    pub read: Instant,
    pub walk: Instant,
}

impl Clocks {
    /// The comparison's own `time`, from now.
    pub fn from_now(time: Duration) -> Clocks {
        let walk = Instant::now() + time;
        Clocks {
            read: walk - time / WALK_PART,
            walk,
        }
    }
}

/// What the folder held when it was last looked at.
#[derive(Debug, Default)]
pub struct Picture {
    items: BTreeMap<Vec<u8>, Item>,
    /// The files the last comparison did not reach, which the next one reads
    /// first: in one order alone, the same files would be left out each time.
    owed: BTreeSet<Vec<u8>>,
    /// Those of the owed whose reading was begun and cut off by the clock, and
    /// how often. They come after the others that are owed, and of them those
    /// cut off least, so a file too large for one comparison's time keeps no
    /// other one back.
    begun: BTreeMap<Vec<u8>, u32>,
}

impl Picture {
    /// **The picture a lay left**: the list has all of it, so no file is read.
    pub fn of_list(entries: &[Entry]) -> Picture {
        let items = entries
            .iter()
            .map(|entry| {
                let item = match entry {
                    Entry::Folder { mode, .. } => Item {
                        kind: Kind::Folder,
                        mode: *mode,
                        bytes: None,
                        sha: None,
                    },
                    Entry::File {
                        sha, mode, bytes, ..
                    } => Item {
                        kind: Kind::File,
                        mode: *mode,
                        bytes: Some(*bytes),
                        sha: Some(*sha),
                    },
                    Entry::Link { target, .. } => link(target),
                };
                (entry.path().to_vec(), item)
            })
            .collect();
        Picture {
            items,
            owed: BTreeSet::new(),
            begun: BTreeMap::new(),
        }
    }

    /// **Read the whole folder again**, and answer what differs. `between` is
    /// called now and then while the folder is read.
    pub fn compare(
        &mut self,
        folder: &OwnedFd,
        clocks: Clocks,
        between: &mut dyn FnMut(),
    ) -> Changes {
        let mut look = Look::new(folder, &self.items, clocks, between);
        let least = self.begun.values().min();
        let (mut first, mut second) = (BTreeSet::new(), BTreeSet::new());
        for path in &self.owed {
            match self.begun.get(path) {
                None => first.insert(path.clone()),
                Some(times) => Some(times) == least && second.insert(path.clone()),
            };
        }
        for owed in [&first, &second] {
            if !owed.is_empty() {
                look.only = Some(owed);
                // A walk that fails here fails again below, where it is answered.
                let _ = walk::walk(folder, &mut look);
                look.only = None;
            }
        }
        let cut = walk::walk(folder, &mut look).err();
        let Look {
            mut new,
            mut unread,
            cut_off,
            ..
        } = look;
        if cut.is_some() {
            // A name not seen is not a name removed.
            for (path, item) in &self.items {
                if !new.contains_key(path) {
                    new.insert(path.clone(), *item);
                    if item.kind == Kind::File {
                        unread.insert(path.clone());
                    }
                }
            }
        }
        let mut list: Vec<Change> = self
            .items
            .keys()
            .chain(new.keys().filter(|path| !self.items.contains_key(*path)))
            .filter_map(|path| change(path, self.items.get(path), new.get(path)))
            .collect();
        list.sort_by_cached_key(|change| list::escape(&change.path));
        let changes = Changes {
            list,
            unread: unread.len() as u64,
            cut: cut.map(|failure| failure.detail),
        };
        self.items = new;
        self.begun.retain(|path, _| unread.contains(path));
        for path in cut_off {
            if unread.contains(&path) {
                *self.begun.entry(path).or_default() += 1;
            }
        }
        self.owed = unread;
        changes
    }

    /// **Look at `path` and the folders on the way to it**, which is all a
    /// write can have changed. `path` is in the grammar of a write's.
    pub fn compare_path(&mut self, folder: &OwnedFd, path: &str, clocks: Clocks) -> Changes {
        let mut between = || {};
        let mut changes = Changes::default();
        let ends = path
            .match_indices('/')
            .map(|(at, _)| at)
            .chain([path.len()]);
        let mut from = 0;
        let mut dir = reading(folder, ".");
        for end in ends {
            let (whole, name) = (&path.as_bytes()[..end], &path[from..end]);
            from = end + 1;
            let Ok(here) = &dir else {
                break;
            };
            let Ok(name) = std::ffi::CString::new(name) else {
                break;
            };
            let old = self.items.get(whole).copied();
            let (new, is_folder) =
                match fstatat(here, name.as_c_str(), AtFlags::AT_SYMLINK_NOFOLLOW) {
                    Ok(stat) => {
                        let mut look = Look::new(folder, &self.items, clocks, &mut between);
                        let item = look.item(here, &name, whole, &stat);
                        if item.is_none() {
                            changes.unread += 1;
                            self.owed.insert(whole.to_vec());
                        } else {
                            self.owed.remove(whole);
                        }
                        (item.or(old), walk::kind(&stat) == SFlag::S_IFDIR)
                    }
                    Err(Errno::ENOENT) => (None, false),
                    Err(_) => break,
                };
            changes
                .list
                .extend(change(whole, old.as_ref(), new.as_ref()));
            match new {
                Some(item) => self.items.insert(whole.to_vec(), item),
                None => self.items.remove(whole),
            };
            if !is_folder {
                break;
            }
            dir = beneath(folder, whole, OFlag::O_RDONLY | OFlag::O_DIRECTORY);
        }
        changes
    }
}

fn link(target: &[u8]) -> Item {
    Item {
        kind: Kind::Link,
        mode: 0,
        bytes: None,
        sha: Some(Sha::of(target)),
    }
}

/// What differs at one path, where anything does.
fn change(path: &[u8], old: Option<&Item>, new: Option<&Item>) -> Option<Change> {
    let (what, kind) = match (old, new) {
        (None, Some(new)) => (What::Made, new.kind),
        (Some(old), None) => (What::Removed, old.kind),
        (Some(old), Some(new)) if old != new => (What::Changed, new.kind),
        _ => return None,
    };
    Some(Change {
        path: path.to_vec(),
        kind,
        what,
        bytes: new.and_then(|item| item.bytes),
        before: old.and_then(|item| item.sha),
        after: new.and_then(|item| item.sha),
    })
}

/// The comparison's walk.
struct Look<'a> {
    folder: &'a OwnedFd,
    old: &'a BTreeMap<Vec<u8>, Item>,
    /// Where it stands, only these files are read and nothing else is noted.
    only: Option<&'a BTreeSet<Vec<u8>>>,
    /// The files whose reading the clock cut off in this comparison.
    cut_off: Vec<Vec<u8>>,
    new: BTreeMap<Vec<u8>, Item>,
    unread: BTreeSet<Vec<u8>>,
    buffer: Vec<u8>,
    clocks: Clocks,
    between: &'a mut dyn FnMut(),
    let_in: Instant,
}

impl<'a> Look<'a> {
    fn new(
        folder: &'a OwnedFd,
        old: &'a BTreeMap<Vec<u8>, Item>,
        clocks: Clocks,
        between: &'a mut dyn FnMut(),
    ) -> Look<'a> {
        Look {
            folder,
            old,
            only: None,
            cut_off: Vec::new(),
            new: BTreeMap::new(),
            unread: BTreeSet::new(),
            buffer: vec![0; PIECE],
            clocks,
            between,
            let_in: Instant::now(),
        }
    }

    fn let_in(&mut self) {
        if self.let_in.elapsed() >= BETWEEN {
            (self.between)();
            self.let_in = Instant::now();
        }
    }

    /// One name's entry, or `None` where it could not be read in time.
    fn item(
        &mut self,
        dir: &OwnedFd,
        name: &std::ffi::CStr,
        path: &[u8],
        stat: &FileStat,
    ) -> Option<Item> {
        let mode = stat.st_mode & 0o7777;
        let bare = |kind| Item {
            kind,
            mode,
            bytes: None,
            sha: None,
        };
        match walk::kind(stat) {
            SFlag::S_IFDIR => Some(bare(Kind::Folder)),
            SFlag::S_IFLNK => {
                let target = readlinkat(dir, name).ok()?;
                Some(link(&target.into_encoded_bytes()))
            }
            SFlag::S_IFREG => {
                if Instant::now() >= self.clocks.read {
                    return None;
                }
                let file = open_file(self.folder, path, mode).ok()?;
                let mut buffer = std::mem::take(&mut self.buffer);
                let failed = |errno: Errno| Failure {
                    word: Word::StoreFailed,
                    detail: errno.to_string(),
                };
                let read = pieces(&file, &mut buffer, self.clocks.read, failed, |_, _| {
                    self.let_in();
                    Ok(())
                });
                self.buffer = buffer;
                if read.is_err() && Instant::now() >= self.clocks.read {
                    self.cut_off.push(path.to_vec());
                }
                let (sha, bytes) = read.ok()?;
                Some(Item {
                    kind: Kind::File,
                    mode,
                    bytes: Some(bytes),
                    sha: Some(sha),
                })
            }
            _ => Some(bare(Kind::Other)),
        }
    }

    fn cut(why: impl Into<String>) -> Failure {
        Failure {
            word: Word::TimeOut,
            detail: why.into(),
        }
    }
}

impl walk::Visitor for Look<'_> {
    type Error = Failure;

    fn fault(&self, what: &'static str, errno: Errno) -> Failure {
        Look::cut(format!("{what}: {errno}"))
    }

    fn before(&mut self) -> Result<(), Failure> {
        if Instant::now() >= self.clocks.walk {
            return Err(Look::cut("the time given is over"));
        }
        self.let_in();
        Ok(())
    }

    /// No call opens such a path, so it counts as not reached.
    fn too_long(&mut self, path: &[u8]) -> Result<(), Failure> {
        self.unread.insert(path.to_vec());
        Ok(())
    }

    fn met(&mut self, met: Met<'_>) -> Result<(), Failure> {
        let Met {
            dir,
            name,
            path,
            stat,
        } = met;
        let file = walk::kind(&stat) == SFlag::S_IFREG;
        if let Some(only) = self.only {
            if file
                && only.contains(&path)
                && let Some(item) = self.item(dir, name, &path, &stat)
            {
                self.new.insert(path, item);
            }
            return Ok(());
        }
        // Read already, among those owed.
        if file && self.new.contains_key(&path) {
            return Ok(());
        }
        match self.item(dir, name, &path, &stat) {
            Some(item) => {
                self.new.insert(path, item);
            }
            None => {
                if let Some(old) = self.old.get(&path) {
                    self.new.insert(path.clone(), *old);
                }
                self.unread.insert(path);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
