//! **The second set, for a fork**, per `weaver-state-Spec` section 3.3 and
//! `weaver-coordinator-state-contract` section 2: a side run's own tables in
//! memory, beside the agent's own, which nothing here reaches.
//!
//! **The side run is answered by a [`Custody`] built over the second set
//! alone**, for each line and each ask. So no code that serves a fork holds the
//! first set's store, its changes file or its save points.

use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use weaver_state::changes::{Follows, Landed, Unread};
use weaver_state::save_point::{NO_SCHEMA_FILE, SavePoint, Stamp};
use weaver_state::{Ask, CustodyFault, Distillate, Election, Store};

use super::{
    Custody, LaidSchema, Restored, TURN_CLOSED, answer_frame, commit_save_point, digest_bytes,
    judge_save_point, land_or_note, parse_distillate, sendable, stand_laid_schema, stand_store,
};

/// How long the making of a fork waits for the drive to take what has landed.
const WRITING: Duration = Duration::from_secs(20);

/// What a member needs to make a second set, and the set while one stands.
#[derive(Default)]
pub(super) struct Forking<'a> {
    /// The laid schema this load stands on, for both sets.
    laid: Option<&'a LaidSchema>,
    election: Option<&'a Election>,
    /// The save point's descriptor, from the line that brought it until its
    /// ask is read.
    pub(super) handed: Option<OwnedFd>,
    side: Option<Side>,
    making: Option<Making>,
    /// The side runs that have ended, so that a late line of one is known.
    ended: Vec<String>,
}

impl<'a> Forking<'a> {
    pub(super) fn over(laid: Option<&'a LaidSchema>, election: &'a Election) -> Self {
        Forking {
            laid,
            election: Some(election),
            ..Forking::default()
        }
    }
}

/// A side run's tables, and what is held for its loop alone.
struct Side {
    run: String,
    session: String,
    store: Box<dyn Store>,
    restored: Restored,
    unlanded: Option<String>,
    append: Option<(String, i64, weaver_state::AppendOutcome)>,
    filter: weaver_state::RuleHolding,
    landed: Option<Landed>,
}

/// A second set whose lines are still coming.
struct Making {
    /// `None` once something refused it: the lines still to come are read and
    /// land nowhere.
    side: Result<Side, &'static str>,
    cut: Cut,
    left: u64,
}

/// The last turn that the fork keeps.
struct Cut {
    run: String,
    turn: u64,
    /// Whether what landed so far ends with that turn.
    reached: bool,
}

impl Cut {
    fn over(&mut self, stamp: &Stamp) {
        self.reached = stamp.run == self.run && stamp.turn == self.turn;
    }

    /// One more line. A line under no turn changes nothing here.
    fn read(&mut self, line: &Distillate) {
        if line.turn.is_some() {
            self.reached = self.ends(line);
        }
    }

    fn ends(&self, line: &Distillate) -> bool {
        line.kind == TURN_CLOSED
            && line.run == self.run
            && line.turn.as_deref() == Some(format!("t-{}", self.turn).as_str())
    }
}

/// One of the two asks, read strictly.
pub(super) enum ForkAsk {
    Fork {
        run: String,
        session: String,
        cut: (String, u64),
        /// The save point it begins as, by its digest, or none.
        save_point: Option<String>,
        /// How many lines follow, or `None` for the member's own file.
        lines: Option<u64>,
    },
    End {
        run: String,
    },
}

/// `fork` and `end_fork` as the contract spells them, or `None` for any other
/// frame.
pub(super) fn parse(line: &str) -> Option<ForkAsk> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let body = value.as_object()?;
    let name = body.get("ask")?.as_str()?;
    let text = |name: &str| body.get(name)?.as_str().map(str::to_string);
    let run = text("run").filter(|run| !run.is_empty())?;
    match name {
        "end_fork" if body.len() == 2 => Some(ForkAsk::End { run }),
        "fork" => {
            let cut = body.get("cut")?.as_object().filter(|cut| cut.len() == 2)?;
            let save_point = match body.get("save-point")? {
                serde_json::Value::Null => None,
                digest => Some(digest.as_str()?.to_string()),
            };
            let (lines, members) = match body.get("from")?.as_str()? {
                "member" => (None, 6),
                "lines" => (Some(body.get("count")?.as_u64()?), 7),
                _ => return None,
            };
            (body.len() == members).then_some(ForkAsk::Fork {
                run,
                session: text("session")?,
                cut: (
                    cut.get("run")?.as_str()?.to_string(),
                    cut.get("turn")?.as_u64()?,
                ),
                save_point,
                lines,
            })
        }
        _ => None,
    }
}

/// **The answer to one of the two asks**, or `None` where the lines it
/// announced are still to come.
pub(super) fn ask(custody: &mut Custody<'_>, ask: ForkAsk) -> Option<String> {
    let handed = custody.fork.handed.take();
    match ask {
        ForkAsk::End { run } => {
            let standing = match &custody.fork.side {
                Some(side) if side.run != run => {
                    fault(&format!(
                        "the end of the fork {run} came and {} stands",
                        side.run
                    ));
                    return None;
                }
                standing => standing.is_some(),
            };
            if standing {
                custody.fork.side = None;
                custody.fork.ended.push(run.clone());
            }
            Some(frame(&serde_json::json!({"end_fork": {"ended": run}})))
        }
        ForkAsk::Fork {
            run,
            session,
            cut: (cut_run, turn),
            save_point,
            lines,
        } => {
            let mut cut = Cut {
                run: cut_run,
                turn,
                reached: false,
            };
            let mut side = begin(
                custody,
                run,
                session,
                save_point.as_deref(),
                handed,
                &mut cut,
            );
            if lines.is_none() {
                side = side.and_then(|side| over_the_members_file(custody, side, &mut cut));
            }
            custody.fork.making = Some(Making {
                side,
                cut,
                left: lines.unwrap_or(0),
            });
            settle(custody)
        }
    }
}

/// Whether the next line of the channel is one that a `fork` announced.
pub(super) fn awaits_a_line(custody: &Custody<'_>) -> bool {
    custody.fork.making.is_some()
}

/// **One announced line**, landed as it landed the first time. A line that the
/// schema refuses lands nowhere, as when the tee brought it. Answers the
/// `fork` ask after the last of them.
pub(super) fn land_announced(custody: &mut Custody<'_>, line: &str) -> Option<String> {
    let making = custody.fork.making.as_mut()?;
    making.left = making.left.saturating_sub(1);
    if let Ok(side) = &mut making.side {
        match parse_distillate(line) {
            Some(line) => match side.land(&line) {
                Ok(()) => making.cut.read(&line),
                Err(why) => {
                    fault(&format!("a line of the fork's does not land: {why}"));
                    making.side = Err("landing");
                }
            },
            None => making.side = Err("landing"),
        }
    }
    settle(custody)
}

/// The answer once every line has come: the set stands whole, or none does.
fn settle(custody: &mut Custody<'_>) -> Option<String> {
    let making = custody.fork.making.take_if(|making| making.left == 0)?;
    let made = making.side.and_then(|side| {
        if making.cut.reached {
            Ok(side)
        } else {
            Err("cut")
        }
    });
    let answer = match made {
        Ok(side) => {
            let landed = match (&side.landed, &side.restored) {
                (Some(landed), _) => serde_json::json!({
                    "run": landed.run, "sequence": landed.sequence, "changes": landed.changes,
                }),
                (None, Restored::Lineage { stamp, .. }) => serde_json::json!({
                    "run": stamp.run, "sequence": stamp.sequence, "changes": 0,
                }),
                (None, _) => return Some(refused("cut")),
            };
            custody.fork.side = Some(side);
            serde_json::json!({"fork": {"forked": landed}})
        }
        Err(why) => return Some(refused(why)),
    };
    Some(frame(&answer))
}

/// **The second set as the save point has it**, on the schema and the election
/// that the first one stands on.
fn begin(
    custody: &Custody<'_>,
    run: String,
    session: String,
    digest: Option<&str>,
    handed: Option<OwnedFd>,
    cut: &mut Cut,
) -> Result<Side, &'static str> {
    let landing = |why: String| {
        fault(&format!("a fork's tables do not stand: {why}"));
        "landing"
    };
    if custody.fork.side.is_some() {
        return Err(landing("one fork stands already".into()));
    }
    let election = custody.fork.election.cloned().unwrap_or_default();
    let mut store = stand_store().map_err(|e| landing(format!("{e:?}")))?;
    let laid = custody.fork.laid;
    if let Some(laid) = laid {
        stand_laid_schema(store.as_mut(), laid).map_err(|e| landing(format!("{e:?}")))?;
    }
    store
        .index_election(&election)
        .map_err(|e| landing(format!("{e:?}")))?;
    let refuse = |why: &str| {
        fault(&format!("a fork's save point is refused: {why}"));
        "save-point"
    };
    let restored = match (digest, handed) {
        (Some(digest), Some(handed)) => {
            let held = weaver_state::save_point::read_handed(handed)
                .map_err(|e| refuse(&e.to_string()))?;
            if held.digest() != digest {
                return Err(refuse("it is not the one that the ask names"));
            }
            adopt(store.as_mut(), &session, laid, &election, &held).map_err(refuse)?;
            cut.over(&held.stamp);
            Restored::Lineage {
                digest: held.digest(),
                stamp: held.stamp.clone(),
                files: held.files.clone(),
            }
        }
        (Some(_), None) => return Err(refuse("no descriptor came with the ask")),
        (None, _) => return Err(refuse("the ask names none")),
    };
    Ok(Side {
        run,
        session,
        store,
        restored,
        unlanded: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        landed: None,
    })
}

/// A save point, judged as at a load, then taken in.
fn adopt(
    store: &mut dyn Store,
    session: &str,
    laid: Option<&LaidSchema>,
    election: &Election,
    held: &SavePoint,
) -> Result<(), &'static str> {
    let schema_file = laid.map_or(NO_SCHEMA_FILE, |laid| laid.sha256.as_str());
    judge_save_point(store, session, schema_file, held)?;
    commit_save_point(store, election, held)
}

/// **The first set's own changes file**, read up to the end of the cut's turn.
/// Nothing of the file or of the first set changes. A cut that the save point
/// itself ends at needs nothing of it.
fn over_the_members_file(
    custody: &Custody<'_>,
    mut side: Side,
    cut: &mut Cut,
) -> Result<Side, &'static str> {
    if cut.reached {
        return Ok(side);
    }
    let Some(keeping) = &custody.keeping else {
        return Err("cut");
    };
    let follows = match &side.restored {
        Restored::Lineage { digest, .. } => {
            Follows::SavePoint(digest_bytes(digest).ok_or("save-point")?)
        }
        _ => return Err("save-point"),
    };
    let read = |change: &[u8]| std::str::from_utf8(change).ok().and_then(parse_distillate);
    let read_to = keeping.read_to(
        follows,
        Instant::now() + WRITING,
        |change| read(change).is_some_and(|line| cut.ends(&line)),
        |change| side.land(&read(change).ok_or("it is no line of the tee's")?),
    );
    match read_to {
        Ok(()) => {
            cut.reached = true;
            Ok(side)
        }
        Err(Unread::Cut) => Err("cut"),
        Err(Unread::Stopped) => Err("changes"),
        Err(Unread::Follows) => Err("save-point"),
        Err(Unread::Fault(why)) => {
            fault(&format!("a fork is refused: {why}"));
            Err("landing")
        }
    }
}

impl Side {
    /// Land one line of the talk before the cut. **The rules' outcomes are the
    /// first run's**, which has them on its record, so none is held here.
    fn land(&mut self, line: &Distillate) -> Result<(), String> {
        match self.store.land(line) {
            Ok(_) => {}
            Err(CustodyFault::LandingRefused(_)) if !self.store.is_table_part(line) => {
                return Ok(());
            }
            Err(fault) => return Err(format!("{fault:?}")),
        }
        let changes = self.landed.as_ref().map_or(0, |landed| landed.changes);
        self.landed = Some(Landed {
            run: line.run.clone(),
            changes: changes + 1,
            sequence: u64::try_from(line.sequence).unwrap_or_default(),
        });
        Ok(())
    }

    /// Serve one line or one ask over this set alone.
    fn serve<R>(
        &mut self,
        room: &weaver_state::save_point::Room,
        schema_file: &str,
        work: impl FnOnce(&mut Custody<'_>) -> R,
    ) -> R {
        let mut custody = Custody {
            store: self.store.as_mut(),
            room,
            session: &self.session,
            schema_file,
            restored: std::mem::replace(&mut self.restored, Restored::Empty),
            pending: None,
            save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
            unlanded: self.unlanded.take(),
            schema_refused: None,
            append: self.append.take(),
            filter: std::mem::take(&mut self.filter),
            keeping: None,
            landed: self.landed.take(),
            landing: 0,
            fork: Forking::default(),
        };
        let answer = work(&mut custody);
        let Custody {
            restored,
            unlanded,
            append,
            filter,
            landed,
            ..
        } = custody;
        self.restored = restored;
        self.unlanded = unlanded;
        self.append = append;
        self.filter = filter;
        self.landed = landed;
        answer
    }
}

/// The second set that stands, for a test that reads its tables.
#[cfg(test)]
pub(super) fn second<'a>(custody: &'a Custody<'_>) -> &'a dyn Store {
    custody
        .fork
        .side
        .as_ref()
        .expect("a fork stands")
        .store
        .as_ref()
}

/// **Where a line of the tee's goes**: `true` where it was dealt with here, and
/// `false` where it is the first set's to land. A line lands in the set of its
/// own run or nowhere.
pub(super) fn takes_line(custody: &mut Custody<'_>, line: &Distillate) -> bool {
    if let Some(side) = &mut custody.fork.side {
        if side.run == line.run {
            side.serve(custody.room, custody.schema_file, |set| {
                land_or_note(set, line)
            });
            return true;
        }
        let why = format!(
            "a line of the run {} came while the fork {} stands, and lands nowhere",
            line.run, side.run
        );
        fault(&why);
        // **The first set has a hole then**, so no save point is taken from it
        // and its file goes no further.
        if !custody.fork.ended.contains(&line.run) {
            if let Some(keeping) = &mut custody.keeping {
                keeping.stop(why.clone());
            }
            custody.unlanded.get_or_insert(why);
        }
        return true;
    }
    if custody.fork.ended.contains(&line.run) {
        fault(&format!(
            "a line of the fork {} came after its end, and lands nowhere",
            line.run
        ));
        return true;
    }
    false
}

/// The answer to an ask while a fork stands, from the second set. **A
/// `snapshot` is refused**, as every refused one is: nothing of a fork is
/// written to the drive.
pub(super) fn answers(custody: &mut Custody<'_>, ask: &Ask) -> Option<Option<String>> {
    let side = custody.fork.side.as_mut()?;
    if matches!(ask, Ask::Snapshot { .. }) {
        let refused = CustodyFault::SavePoint("a fork takes no save point".into());
        return Some(sendable(ask, Err(refused)));
    }
    Some(side.serve(custody.room, custody.schema_file, |set| {
        sendable(ask, answer_frame(ask, set))
    }))
}

fn refused(why: &str) -> String {
    frame(&serde_json::json!({"fork": {"refused": why}}))
}

fn frame(answer: &serde_json::Value) -> String {
    super::one_line(serde_json::json!({"answer": answer}).to_string())
}

fn fault(why: &str) {
    eprintln!("{}", serde_json::json!({"state_fault": why}));
}
