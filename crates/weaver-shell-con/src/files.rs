//! **The folder's lay and save** (`weaver-shell-con-Spec` section 5): the store,
//! the lists admin names to keep, and the facts file that says what the store
//! holds.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::{OFlag, openat, renameat};
use nix::sys::stat::{Mode, SFlag, fchmod, fstat};
use nix::unistd::{UnlinkatFlags, unlinkat};

use crate::list::Sha;
use crate::picture::{COMPARE, Changes, Clocks, Picture};
use crate::start::log_line;
use crate::store::{Failure, Laid, Saved, Store, Word};

/// The lists to keep, in the socket's folder: admin's, laid before shell-con
/// starts.
const KEEP: &str = "keep";
/// The facts file beside it, and the name it is written under.
const FACTS: &str = "files";
const FACTS_NEW: &str = ".files.new";
/// The longest `keep` read, which holds about a million lists.
const KEEP_MOST: u64 = 64 << 20;

/// The store, and what shell-con knows of its folder.
pub struct Files {
    store: Store,
    /// `keep` as read at the start.
    keep: Vec<u8>,
    laid: bool,
    /// What the folder held at the lay or at the last save.
    folder: u64,
    /// What the folder held at the lay or after the last call.
    picture: Picture,
}

impl Files {
    /// Open the store in `store` and read `keep` from `serve`.
    pub fn open(store: &OwnedFd, serve: &OwnedFd, limit: u64) -> Result<Files, String> {
        let store = Store::open(store, limit)
            .map_err(|failure| format!("{}: {}", failure.word.as_str(), failure.detail))?;
        Ok(Files {
            store,
            keep: read_keep(serve)?,
            laid: false,
            folder: 0,
            picture: Picture::default(),
        })
    }

    /// Whether a lay has succeeded.
    pub fn laid(&self) -> bool {
        self.laid
    }

    /// Lay `list` into `folder`, which is empty; `None` lays nothing.
    pub fn lay(
        &mut self,
        folder: &OwnedFd,
        list: Option<Sha>,
        deadline: Instant,
    ) -> Result<Laid, Failure> {
        let laid = match list {
            Some(list) => self.store.lay(folder, list, deadline)?,
            None => Laid {
                files: 0,
                bytes: 0,
                entries: Vec::new(),
            },
        };
        self.laid = true;
        self.folder = laid.bytes;
        self.picture = Picture::of_list(&laid.entries);
        Ok(laid)
    }

    /// What a program's call changed in `folder`, as far as `time` reaches.
    pub fn compare(
        &mut self,
        folder: &OwnedFd,
        time: Duration,
        between: &mut dyn FnMut(),
    ) -> Changes {
        self.picture
            .compare(folder, Clocks::from_now(time), between)
    }

    /// What a write of `path` changed in `folder`.
    pub fn compare_path(&mut self, folder: &OwnedFd, path: &str) -> Changes {
        self.picture
            .compare_path(folder, path, Clocks::from_now(COMPARE))
    }

    /// Save `folder`. **A full store is answered only after the lists not kept
    /// were removed and the save was tried once more**, within the same
    /// deadline.
    pub fn save(
        &mut self,
        folder: &OwnedFd,
        deadline: Instant,
        log: &mut dyn Write,
    ) -> Result<Saved, Failure> {
        let mut saved = self.store.save(folder, deadline);
        if matches!(&saved, Err(failure) if failure.word == Word::StoreFull)
            && self.tidy(true, deadline, log)
        {
            saved = self.store.save(folder, deadline);
        }
        if let Ok(saved) = &saved {
            self.folder = saved.bytes;
        }
        saved
    }

    /// Remove the lists `keep` does not name and this run has not used, and the
    /// contents no list left names ([`Store::tidy`]). Whether it was done;
    /// where not, the log says why.
    pub fn tidy(&mut self, leftovers: bool, deadline: Instant, log: &mut dyn Write) -> bool {
        let done = parse_keep(&self.keep)
            .map_err(|why| format!("the tidying removed nothing: {why}"))
            .and_then(|keep| self.store.tidy(&keep, leftovers, deadline));
        if let Err(why) = &done {
            log_line(log, &format!("weaver-shell-con: {why}"));
        }
        done.is_ok()
    }

    /// Write the facts file into `serve`. One that cannot be written is a line
    /// in the log and nothing more.
    pub fn tell(&self, serve: &OwnedFd, log: &mut dyn Write) {
        let facts = self.store.facts(self.folder);
        let list = facts
            .list
            .map_or_else(|| "null".to_string(), |list| format!("\"{list}\""));
        let line = format!(
            "{{\"list\":{list},\"folder\":{},\"store\":{},\"limit\":{},\"room\":{}}}\n",
            facts.folder, facts.store, facts.limit, facts.room
        );
        if let Err(why) = replace(serve, line.as_bytes()) {
            log_line(log, &format!("weaver-shell-con: the facts file: {why}"));
        }
    }
}

fn read_keep(serve: &OwnedFd) -> Result<Vec<u8>, String> {
    let fault = |why: String| format!("{KEEP}: {why}");
    let file = openat(
        serve,
        KEEP,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| fault(errno.to_string()))?;
    let stat = fstat(&file).map_err(|errno| fault(errno.to_string()))?;
    if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT != SFlag::S_IFREG {
        return Err(fault("is not a regular file".to_string()));
    }
    let mut bytes = Vec::new();
    std::fs::File::from(file)
        .take(KEEP_MOST + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| fault(error.to_string()))?;
    if bytes.len() as u64 > KEEP_MOST {
        return Err(fault(format!("passes {KEEP_MOST} bytes")));
    }
    Ok(bytes)
}

/// **The lists to keep**: one SHA-256 on each line, each line closed, nothing
/// else. It may be empty.
pub fn parse_keep(text: &[u8]) -> Result<BTreeSet<Sha>, String> {
    text.split_inclusive(|&byte| byte == b'\n')
        .enumerate()
        .map(|(at, line)| {
            line.strip_suffix(b"\n")
                .and_then(Sha::parse)
                .ok_or_else(|| format!("{KEEP}: line {} is no sha256 on a line", at + 1))
        })
        .collect()
}

/// Write `line` under another name and rename it over the facts file, so that
/// a reader meets a whole line.
fn replace(serve: &OwnedFd, line: &[u8]) -> Result<(), String> {
    match unlinkat(serve, FACTS_NEW, UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => {}
        Err(errno) => return Err(format!("{FACTS_NEW}: {errno}")),
    }
    let mode = Mode::from_bits_truncate(0o640);
    let file = openat(
        serve,
        FACTS_NEW,
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        mode,
    )
    .map_err(|errno| format!("{FACTS_NEW}: {errno}"))?;
    fchmod(&file, mode).map_err(|errno| format!("{FACTS_NEW}: {errno}"))?;
    std::fs::File::from(file)
        .write_all(line)
        .map_err(|error| format!("{FACTS_NEW}: {error}"))?;
    renameat(serve, FACTS_NEW, serve, FACTS).map_err(|errno| format!("{FACTS}: {errno}"))
}

#[cfg(test)]
mod tests;
