//! Which changes file a run writes, reads and removes, per
//! `weaver-state-Spec` section 3.1: the files' names, the one a load lands,
//! and what a save point does to them.

use std::os::fd::{AsFd, BorrowedFd};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use super::{
    Behind, ChangesFault, ChangesWriter, Follows, HEADER_BYTES, MADE, Queued, WAITING_BOUND, read,
    remove,
};

/// How long the member waits at its end for the drive to take what waits.
const LEAVING: Duration = Duration::from_secs(20);

/// **What the opener asks of the changes file**, two facts that the
/// coordinator loop knows and the member does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    /// Land the file that follows the save point: every load but one whose
    /// save point the operator named.
    pub land: bool,
    /// Write this run's changes: every run that serves.
    pub keep: bool,
}

/// **What a load landed from the file**, for the record: whose changes, how
/// many, and the last one's sequence number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landed {
    pub run: String,
    pub changes: u64,
    pub sequence: u64,
}

/// The changes files of one member's room.
pub struct Keeping<'a> {
    room: BorrowedFd<'a>,
    keep: bool,
    /// The save point this run's next file follows.
    follows: Follows,
    /// The highest number a file of the room has had.
    number: u64,
    /// Files that stand and are not written: each goes once a save point is
    /// proved.
    older: Vec<String>,
    /// The thread that removes the files before the last proved save point. It
    /// answers the ones that would not go, for the next save point to try.
    clearing: Option<Receiver<Vec<String>>>,
    /// This run's file. **It is begun before the member answers its load**, so
    /// that no question waits on its making, and [`Keeping::leave`] removes
    /// one that holds no finished turn. After a save point it is begun at the
    /// next change.
    writer: Option<(String, ChangesWriter)>,
    /// Whether this run's file holds the end of a turn.
    turn_ended: bool,
    /// What landed since a save point was taken and not yet acknowledged.
    since: Option<Vec<(Vec<u8>, bool)>>,
    /// The bytes `since` holds, and how many it may.
    since_bytes: u64,
    since_bound: u64,
    /// Why nothing more is written in this run.
    stopped: Option<String>,
}

impl<'a> Keeping<'a> {
    /// Look at the room's files and, where the opener asks for it, find the
    /// changes to land. **Only the newest file is looked at**: an older one
    /// stands because the operator named a save point and so gave its turns
    /// up, and they never come back.
    ///
    /// `ends_a_turn` judges one change, and `land` lands one. The first
    /// reading finds the last finished turn, and the second lands up to it, so
    /// that nothing after it is ever landed.
    pub fn stand(
        room: BorrowedFd<'a>,
        follows: Follows,
        wanted: Wanted,
        ends_a_turn: impl Fn(&[u8]) -> bool,
        mut land: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<Keeping<'a>, ChangesFault> {
        let mut numbers = numbers(room)?;
        let newest = numbers.last().copied();
        let mut keeping = Keeping {
            room,
            keep: wanted.keep,
            follows,
            number: newest.unwrap_or(0),
            older: Vec::new(),
            clearing: None,
            writer: None,
            turn_ended: false,
            since: None,
            since_bytes: 0,
            since_bound: WAITING_BOUND,
            stopped: None,
        };
        if wanted.land
            && let Some(newest) = newest
        {
            let name = name(newest);
            if let Some(mut file) = read(room, &name)?
                && file.follows == follows
            {
                let mut cut = HEADER_BYTES;
                while let Some(change) = file.next_change()? {
                    if ends_a_turn(&change.bytes) {
                        cut = change.ends_at;
                    }
                }
                if cut > HEADER_BYTES
                    && let Some(mut file) = read(room, &name)?
                {
                    while let Some(change) = file.next_change()? {
                        land(&change.bytes).map_err(|why| {
                            ChangesFault::new(&name, format!("a change does not land: {why}"))
                        })?;
                        if change.ends_at >= cut {
                            break;
                        }
                    }
                }
                if wanted.keep {
                    let writer = ChangesWriter::resume(room, &name, cut)?;
                    keeping.turn_ended = cut > HEADER_BYTES;
                    keeping.writer = Some((name, writer));
                    numbers.pop();
                }
            }
        }
        keeping.older = numbers.into_iter().map(self::name).collect();
        // **Here and not at the first change**: the load's answer is waited
        // for long enough for a slow drive's syncs, and the questions after
        // the first change are not.
        if wanted.keep && keeping.writer.is_none() {
            keeping.begin(ChangesWriter::begin);
        }
        Ok(keeping)
    }

    /// One change landed in memory: it joins the queue. Nothing here waits
    /// for the drive: the file of the first change after a save point is made
    /// by its writer's own thread.
    ///
    /// **Answers `false` where more landed since a save point was taken than
    /// may be held for it**: its acknowledgement never came, so the save point
    /// is given up, the caller discards it, and this run's file goes on as it
    /// was. Nothing is lost, since that file has every change.
    #[must_use]
    pub fn landed(&mut self, change: &[u8], ends_a_turn: bool) -> bool {
        self.write(change, ends_a_turn);
        let Some(since) = self.since.as_mut().filter(|_| self.keep) else {
            return true;
        };
        self.since_bytes += change.len() as u64;
        if self.since_bytes > self.since_bound {
            self.abandoned();
            return false;
        }
        since.push((change.to_vec(), ends_a_turn));
        true
    }

    fn write(&mut self, change: &[u8], ends_a_turn: bool) {
        if !self.keep || self.stopped.is_some() {
            return;
        }
        if self.writer.is_none() {
            self.begin(|room, name, follows| {
                let room = room
                    .try_clone_to_owned()
                    .map_err(|e| ChangesFault::new(name, format!("hold the room: {e}")))?;
                ChangesWriter::begin_behind(room, name, follows)
            });
        }
        let Some((_, writer)) = &self.writer else {
            return;
        };
        if writer.queue(change.to_vec()) == Queued::Stopped {
            let why = writer.behind().stopped;
            self.stop(why.unwrap_or_else(|| "the writer stopped".into()));
        } else {
            self.turn_ended |= ends_a_turn;
        }
    }

    /// Make this run's next file. One that cannot be made stops the writing
    /// and says so, and the run goes on.
    fn begin(
        &mut self,
        begins: impl FnOnce(BorrowedFd<'_>, &str, Follows) -> Result<ChangesWriter, ChangesFault>,
    ) {
        let name = name(self.number + 1);
        match begins(self.room, &name, self.follows) {
            Ok(writer) => {
                self.number += 1;
                self.writer = Some((name, writer));
            }
            Err(fault) => self.stop(fault.to_string()),
        }
    }

    /// **Write no more in this run**, and say so once: a file with a hole is
    /// worth nothing, and what stands in it is whole up to here.
    pub fn stop(&mut self, why: String) {
        if self.keep && self.stopped.is_none() {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!(
                    "this run's changes no longer reach the drive as they land: {why}"
                )})
            );
            self.stopped = Some(why);
        }
    }

    /// A save point was taken from what has landed so far. What lands before
    /// its acknowledgement belongs to the next file as well.
    pub fn taken(&mut self) {
        self.since = Some(Vec::new());
        self.since_bytes = 0;
    }

    /// The save point was not finished: this run's file goes on as it was.
    pub fn abandoned(&mut self) {
        self.since = None;
    }

    /// **The save point was read back and is the one in memory**, so every
    /// file before it goes, and what landed since begins a new one that
    /// follows it. A run whose writer had stopped begins again here, since the
    /// save point holds what its file lacks.
    ///
    /// **Nothing here waits for the drive**: the files go on a thread of their
    /// own, and [`Keeping::leave`] waits for it. A file that is still there at
    /// a load follows an older save point, so that load lands none of it.
    pub fn proved(&mut self, digest: [u8; 32]) {
        self.clear();
        self.follows = Follows::SavePoint(digest);
        self.turn_ended = false;
        self.stopped = None;
        for (change, ends_a_turn) in self.since.take().unwrap_or_default() {
            self.write(&change, ends_a_turn);
        }
    }

    /// Remove every file before the save point, on a thread.
    fn clear(&mut self) {
        let writer = self.writer.take().map(|(name, writer)| {
            self.older.push(name);
            writer
        });
        let mut names = std::mem::take(&mut self.older);
        let before = self.clearing.take();
        let (answers, clearing) = channel();
        let cleared = self.room.try_clone_to_owned().and_then(|room| {
            std::thread::Builder::new()
                .name("state-clearing".into())
                .spawn(move || {
                    // The older file's batch in hand ends first.
                    drop(writer);
                    names.extend(
                        before
                            .and_then(|before| before.recv().ok())
                            .unwrap_or_default(),
                    );
                    names.retain(|name| {
                        let gone = remove(room.as_fd(), name);
                        if let Err(fault) = &gone {
                            eprintln!("{}", serde_json::json!({"state_fault": fault.to_string()}));
                        }
                        gone.is_err()
                    });
                    let _ = answers.send(names);
                })
        });
        match cleared {
            Ok(_) => self.clearing = Some(clearing),
            // The files stand until a load sees them, and that load's first
            // save point removes them.
            Err(e) => eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("the older changes files stay: {e}")})
            ),
        }
    }

    /// How far behind the drive is, and why nothing more is written where that
    /// is so.
    pub fn behind(&self) -> Behind {
        let mut behind = match &self.writer {
            Some((_, writer)) => writer.behind(),
            None => Behind {
                bytes: 0,
                changes: 0,
                oldest: None,
                stopped: None,
            },
        };
        if self.stopped.is_some() {
            behind.stopped.clone_from(&self.stopped);
        }
        behind
    }

    /// Wait until the drive has what landed, or until the deadline.
    pub fn drain(&self, deadline: Instant) -> bool {
        self.writer
            .as_ref()
            .is_none_or(|(_, writer)| writer.drain(deadline))
    }

    /// The member ends. What waits is written, and a file that holds no
    /// finished turn is removed, since no load would land any of it: after an
    /// unload's save point there is none. **A drive that hangs does not hold
    /// the member**: past the bound its thread is left behind for the
    /// process's end.
    pub fn leave(mut self) {
        let deadline = Instant::now() + LEAVING;
        self.leave_file(deadline);
        if let Some(clearing) = self.clearing.take()
            && clearing
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .is_err()
        {
            eprintln!(
                "{}",
                serde_json::json!({
                    "state_fault": "the older changes files were not removed before the member ended"
                })
            );
        }
    }

    fn leave_file(&mut self, deadline: Instant) {
        let Some((name, writer)) = self.writer.take() else {
            return;
        };
        if !writer.drain(deadline) {
            let behind = writer.behind();
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!(
                    "{} changes did not reach the drive before the member ended{}",
                    behind.changes,
                    behind.stopped.map(|why| format!(": {why}")).unwrap_or_default()
                )})
            );
            std::mem::forget(writer);
            return;
        }
        drop(writer);
        if !self.turn_ended
            && let Err(fault) = remove(self.room, &name)
        {
            eprintln!("{}", serde_json::json!({"state_fault": fault.to_string()}));
        }
    }
}

const PREFIX: &str = "changes-";

fn name(number: u64) -> String {
    format!("{PREFIX}{number}")
}

/// The numbers of the changes files that stand, ascending. A begin that was
/// cut off left its file under another name, and it is removed here.
fn numbers(room: BorrowedFd<'_>) -> Result<Vec<u64>, ChangesFault> {
    use nix::fcntl::OFlag;
    let fault = |e: nix::errno::Errno| ChangesFault::new(PREFIX, format!("list the room: {e}"));
    let mut listing = nix::dir::Dir::openat(
        room,
        ".",
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(fault)?;
    let mut numbers = Vec::new();
    let mut cut_off = Vec::new();
    for entry in listing.iter() {
        let entry = entry.map_err(fault)?;
        let Ok(entry) = entry.file_name().to_str() else {
            continue;
        };
        if entry.starts_with(&format!("{MADE}{PREFIX}")) {
            cut_off.push(entry.to_string());
        }
        // Only the spelling this file gives is one of its names.
        if let Some(number) = entry
            .strip_prefix(PREFIX)
            .and_then(|number| number.parse::<u64>().ok())
            && name(number) == entry
        {
            numbers.push(number);
        }
    }
    for entry in cut_off {
        remove(room, &entry)?;
    }
    numbers.sort_unstable();
    Ok(numbers)
}

#[cfg(test)]
mod tests;
