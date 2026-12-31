//! Which changes file a run writes, reads and removes, per
//! `weaver-state-Spec` section 3.1: the files' names, the one a load lands,
//! and what a save point does to them.

use std::os::fd::BorrowedFd;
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

/// Why this run's file does not give what a fork asks of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The file does not hold the end of that turn.
    Cut,
    /// Not every change reaches the drive any more.
    Stopped,
    /// It follows another save point.
    Follows,
    /// It does not read, or a change of it does not land.
    Fault(String),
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
            keeping.begin();
        }
        Ok(keeping)
    }

    /// **This run's file read up to the change that `ends` names**, for a fork
    /// (`weaver-state-Spec` section 3.3): each change up to it, that one among
    /// them, goes to `land`. What still waits for the drive is written first,
    /// until `deadline`. The file and its writer stay as they are.
    pub fn read_to(
        &self,
        follows: Follows,
        deadline: Instant,
        ends: impl Fn(&[u8]) -> bool,
        mut land: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), Unread> {
        if self.stopped.is_some() {
            return Err(Unread::Stopped);
        }
        let Some((name, writer)) = &self.writer else {
            return Err(Unread::Cut);
        };
        if !writer.drain(deadline) || writer.behind().stopped.is_some() {
            return Err(Unread::Stopped);
        }
        let open = || match read(self.room, name) {
            Ok(Some(file)) if file.follows == follows => Ok(file),
            Ok(Some(_)) => Err(Unread::Follows),
            Ok(None) => Err(Unread::Cut),
            Err(fault) => Err(Unread::Fault(fault.to_string())),
        };
        let fault = |fault: ChangesFault| Unread::Fault(fault.to_string());
        let mut cut = None;
        let mut file = open()?;
        while let Some(change) = file.next_change().map_err(fault)? {
            if ends(&change.bytes) {
                cut = Some(change.ends_at);
                break;
            }
        }
        let cut = cut.ok_or(Unread::Cut)?;
        let mut file = open()?;
        while let Some(change) = file.next_change().map_err(fault)? {
            land(&change.bytes)
                .map_err(|why| Unread::Fault(format!("a change does not land: {why}")))?;
            if change.ends_at >= cut {
                break;
            }
        }
        Ok(())
    }

    /// One change landed in memory: it joins the queue. Nothing here waits
    /// for the drive but the first change after a save point, whose file is
    /// made here.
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
            self.begin();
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
    fn begin(&mut self) {
        let name = name(self.number + 1);
        match ChangesWriter::begin(self.room, &name, self.follows) {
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
    pub fn proved(&mut self, digest: [u8; 32]) {
        if let Some((name, writer)) = self.writer.take() {
            drop(writer);
            self.older.push(name);
        }
        let room = self.room;
        self.older.retain(|name| {
            let gone = remove(room, name);
            if let Err(fault) = &gone {
                eprintln!("{}", serde_json::json!({"state_fault": fault.to_string()}));
            }
            gone.is_err()
        });
        self.follows = Follows::SavePoint(digest);
        self.turn_ended = false;
        self.stopped = None;
        for (change, ends_a_turn) in self.since.take().unwrap_or_default() {
            self.write(&change, ends_a_turn);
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
        let Some((name, writer)) = self.writer.take() else {
            return;
        };
        if !writer.drain(Instant::now() + LEAVING) {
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
