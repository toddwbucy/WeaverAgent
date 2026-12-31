//! conforms: state-serve-restricts-to-the-session
//! conforms: state-preload-door-stands-only-diagnostic
//! conforms: state-replay-answers-at-the-seal
//! conforms: state-preload-door-refuses-the-agent
//!
//! The member's process: take the first door's end with the process, read
//! the election, stand the store, and land distillates until the channel
//! closes. Per `weaver-coordinator-state-contract` as ruled 2026-08-26, the
//! seam is a connected socketpair with no name: admin creates it at this
//! process's spawn, this member inherits its end at the fixed number
//! below, and possession authenticates, so no bind, no credential, and no
//! wait exist on this door. The arguments are the territory and, where the
//! party that stands this member names one, the preload socket.
//!
//! **The second door stands where that second argument does**, per
//! `weaver-state-Spec` section 4, and it carries this member's one
//! credential judgment: admit the operator principal, refuse every other
//! peer. Both doors are served from one loop by `poll`, so the store keeps
//! one owner and a distillate lands the same way whichever door carried
//! it, which is the mechanism of the contract's indistinguishability
//! claim.

use std::io::Read;

mod fork;
#[cfg(feature = "sqlite")]
mod member;

use weaver_state::save_point::{Room, SavePoint, schema_digest};
use weaver_state::{
    Ask, Election, Restored, SavePointAnswer, Store, parse_ask, parse_distillate,
    render_finished_answer, render_grants_answer, render_identity_answer, render_read_answer,
    render_recall_answer, render_replay_answer, render_restored_answer, render_shape_answer,
    render_snapshot_answer,
};

/// The first door's end arrives at this descriptor number, the fixed
/// convention between this member and admin that `weaver-state-Spec`
/// section 2 leaves to this act: the number after the three standard
/// streams, armed by admin's spawn path and inherited with the process.
const FIRST_DOOR_FD: std::os::fd::RawFd = 3;

/// The save point a load restores arrives at this descriptor, the fixed
/// convention beside the first door's that `weaver-state-Spec` section 2
/// leaves to this act: the number after the door's, armed by admin's spawn
/// path where a save point stands and left closed where none does, which is
/// an agent's first load. Probed before it is adopted, a regular file open
/// for reading and nothing else.
const SAVE_POINT_FD: std::os::fd::RawFd = 4;

/// The run lock's open file description arrives at this number, the one fixed
/// number admin's start step hands every constituent of a run, per
/// `weaver-state-Spec` section 2 and `weaver-admin-Spec` section 3: the member
/// holding it is what lets the next load find a member a killed load left.
const RUN_LOCK_FD: std::os::fd::RawFd = 9;

/// The bound on one answer frame, one mebibyte per
/// `weaver-coordinator-state-contract` section 3, the one number both ends
/// hold, matched by the harness's `ANSWER_BOUND_BYTES` on what it reads: an
/// answer past this size is a fault answered with silence, per the
/// contract's clause that custody never invents an answer shape for a
/// fault. The harness spends it at the sender for the seeding, per
/// `weaver-coordinator-Spec` section 6.1, so the identity answer stays under
/// it by construction.
const ANSWER_BOUND: usize = 1024 * 1024;

/// The bound on the `replay` answer alone, sixteen mebibytes per
/// `weaver-coordinator-state-contract` section 3, matched by the harness's
/// `REPLAY_ANSWER_BOUND_BYTES`: that answer is a session's elected events
/// whole, and grows with the conversation where no other answer does.
const REPLAY_ANSWER_BOUND: usize = 16 * 1024 * 1024;

/// The bound on the answer's write: a peer that takes nothing for this
/// long has stopped reading, and a custodian wedged on its behalf would
/// cost the session its custody, so the seam retires instead, holdings
/// standing.
const RESPOND_WAIT_MS: u16 = 2_000;

fn main() -> std::process::ExitCode {
    // **The first act**, per `weaver-state-Spec` section 2: the run lock's
    // descriptor is marked close-on-exec and kept for the member's life. Its
    // absence is said, never silent: a member without it is one a later load
    // cannot see.
    match keep_run_lock(RUN_LOCK_FD) {
        Ok(true) => {}
        Ok(false) => eprintln!(
            "{}",
            serde_json::json!({
                "state_notice": "no run lock at descriptor 9: not started by admin's start step"
            })
        ),
        // A present run lock left inheritable is refused, never served on.
        Err(error) => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "state_fault": format!("the run lock could not be made close-on-exec: {error}")
                })
            );
            return std::process::ExitCode::FAILURE;
        }
    }
    // Refuse before either mode can read the channel or open a room. Room::open
    // clears stale parts, which an engine-less build has no reason to touch.
    if !cfg!(feature = "sqlite") {
        eprintln!(
            "{}",
            serde_json::json!({"state_fault": format!("{:?}", missing_engine())})
        );
        return std::process::ExitCode::FAILURE;
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "sqlite")]
    if let Some(result) = member::dispatch(&arguments, FIRST_DOOR_FD, SAVE_POINT_FD) {
        return result;
    }
    member_entry(arguments.into_iter(), FIRST_DOOR_FD, SAVE_POINT_FD)
}

fn missing_engine() -> weaver_state::CustodyFault {
    weaver_state::CustodyFault::StoreUnavailable(
        "sqlite engine is not compiled into this binary".into(),
    )
}

fn stand_store() -> Result<Box<dyn Store>, weaver_state::CustodyFault> {
    #[cfg(feature = "sqlite")]
    {
        Ok(Box::new(weaver_state::engine::sqlite::Sqlite::stand()?))
    }
    #[cfg(not(feature = "sqlite"))]
    {
        Err(missing_engine())
    }
}

/// Marks the inherited run lock close-on-exec and never closes it: the member
/// reads nothing through it and writes nothing, holding it being the whole of
/// its use, and it closes no descriptor it was not told about. A number
/// holding nothing, a hand-run member, is skipped, and only `EBADF` reads as
/// nothing: any other failure is an error the member refuses to start on.
fn keep_run_lock(fd: std::os::fd::RawFd) -> std::io::Result<bool> {
    // SAFETY: F_GETFD on a number that may hold nothing fails with EBADF and
    // touches nothing.
    let flags = unsafe { nix::libc::fcntl(fd, nix::libc::F_GETFD) };
    if flags == -1 {
        let error = std::io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(nix::libc::EBADF) => Ok(false),
            _ => Err(error),
        };
    }
    // SAFETY: as above, on a number that holds a descriptor.
    if unsafe { nix::libc::fcntl(fd, nix::libc::F_SETFD, flags | nix::libc::FD_CLOEXEC) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(true)
}

fn member_entry(
    arguments: impl Iterator<Item = String>,
    first_door: std::os::fd::RawFd,
    save_point_fd: std::os::fd::RawFd,
) -> std::process::ExitCode {
    // **The preload name is a second argument and its absence is a serving
    // load**, per `weaver-state-Spec` section 4: the name reaches the
    // member on the vector because no exchange this member holds carries a
    // path. The first door rides no argument at all, its end inherited at
    // the fixed number above.
    // **No flag rides the vector**, per `weaver-state-Spec` section 2: the
    // one engine is the embedded one, so the engine flag left the vector with
    // the service engine and its three flags, on the operator's ruling of
    // 2026-10-02 on #1, and a vector still carrying any flag refuses.
    let Some(vector) = StoreVector::parse(arguments) else {
        eprintln!(
            "{}",
            serde_json::json!({
                "state_fault":
                    "usage: weaver-state <territory> [preload-socket]"
            })
        );
        return std::process::ExitCode::FAILURE;
    };
    let StoreVector {
        territory,
        preload_socket,
    } = vector;

    // The inherited end is this process's by construction: admin armed it
    // onto the fixed number in the spawn path itself. **The number is probed
    // before it is adopted**, because a hand-run process holds whatever its
    // shell left at that number, or nothing: adopting a stranger's
    // descriptor would read it as seam traffic and close it on exit, and
    // adopting a closed number would alias whatever the store opens next.
    // The probe borrows and owns nothing, so a refusal closes nothing that
    // is not this process's to close.
    {
        // SAFETY: the borrow reads one socket option and adopts nothing.
        let probe = unsafe { std::os::fd::BorrowedFd::borrow_raw(first_door) };
        match nix::sys::socket::getsockopt(&probe, nix::sys::socket::sockopt::SockType) {
            Ok(nix::sys::socket::SockType::Stream) => {}
            _ => {
                eprintln!(
                    "{}",
                    serde_json::json!({
                        "state_fault":
                            "the first door's number holds no stream socket: not started by admin"
                    })
                );
                return std::process::ExitCode::FAILURE;
            }
        }
    }
    // SAFETY: the fixed number is the spawn convention's, armed by the one
    // party that starts this process, probed above, and adopted exactly
    // once.
    let mut channel = unsafe {
        use std::os::fd::FromRawFd;
        std::os::unix::net::UnixStream::from_raw_fd(first_door)
    };
    // **The save point arrives as a descriptor and never as a path**, per
    // `weaver-state-Spec` section 2, probed before it is adopted and before
    // this process opens anything of its own, so a number left closed by the
    // spawn is read as closed and never as the first thing the member opened:
    // a number holding nothing is an agent's first load, and a number holding
    // anything but a sound save point in a regular file is a fault the member
    // refuses to start on, because admin judged the bytes at the inventory
    // and a disagreement here is a load that did not finish standing.
    let handed = match weaver_state::save_point::read_descriptor(save_point_fd) {
        Ok(handed) => handed,
        Err(fault) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("the save point descriptor refuses: {fault}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    // **The room is opened once by its path and held as a descriptor**, per
    // `weaver-state-Spec` section 2: every save point is written and read
    // through it, and the `grants` ask reads its boundary through it.
    let room = match Room::open(std::path::Path::new(&territory)) {
        Ok(room) => room,
        Err(fault) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("the room does not open: {fault}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };
    let mut store = match stand_store() {
        Ok(store) => store,
        Err(fault) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("{fault:?}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    // The election opens the flow, per the contract: the first line is the
    // opener, and the indexes stand before the first distillate.
    let mut lines = LineReader::new(&mut channel);
    let Some(opener) = lines.next_line() else {
        // A channel closed before its opener is a load that did not finish
        // standing, and an empty stand is the honest outcome.
        return std::process::ExitCode::SUCCESS;
    };
    // **The session the opener declared bounds every answer.** Held for the
    // channel's life beside the election, per the contract's amended term.
    // An opener that names none leaves it empty, which matches no row, so a
    // custodian that could not learn its session answers nothing rather than
    // answering across every session the file holds - the defect this
    // repairs, where unbounded reads looked perfectly well formed.
    let session = parse_session(&opener).unwrap_or_default();
    let Some(election) = parse_election(&opener) else {
        eprintln!(
            "{}",
            serde_json::json!({"state_fault": "malformed election in first-door opener"})
        );
        return std::process::ExitCode::FAILURE;
    };
    // **The agent's laid schema stands before anything else**, per
    // `weaver-state-Spec` section 3: each named query proved, then each
    // declared table stood, whole or not at all. The opener carries it under
    // a serving or `Seeding` binding, and none under a diagnostic one or at
    // the preload door, where the member stands under no schema. A schema
    // that does not stand refuses the opener: the member says why, stands no
    // save point, and the `restored` ask answers the refusal.
    let laid = match parse_laid_schema(&opener) {
        Ok(laid) => laid,
        Err(why) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("malformed laid schema in first-door opener: {why}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };
    let schema_file = laid
        .as_ref()
        .map(|laid| laid.sha256.clone())
        .unwrap_or_else(|| weaver_state::save_point::NO_SCHEMA_FILE.to_string());
    let schema_refused = match laid
        .as_ref()
        .map(|laid| stand_laid_schema(store.as_mut(), laid))
    {
        None | Some(Ok(())) => None,
        Some(Err(LaidFault::Refused(reason))) => Some(reason),
        Some(Err(LaidFault::Store(fault))) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("the store failed while the laid schema stood: {fault}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };
    // **The election's indexes are schema**, on the operator's ruling of
    // 2026-12-11 that the tee's filter is part of the schema: they stand
    // before a save point is judged, so the catalog a save point is compared
    // with is this load's whole.
    if let Err(fault) = store.index_election(&election) {
        eprintln!(
            "{}",
            serde_json::json!({"state_fault": format!("{fault:?}")})
        );
        return std::process::ExitCode::FAILURE;
    }
    // **The save point is judged against the opener's schema and the
    // outcome held**, per `weaver-state-Spec` section 3: a save point taken
    // under the laid schema this standing stands, its `schema-file` the
    // opener's sha256 and its catalog this store's, is adopted whole, one
    // under another is refused and the member stands empty, and the
    // `restored` ask answers whichever it was, immediately and from here on.
    let restored = match (schema_refused.clone(), handed) {
        (Some(reason), _) => Restored::Refused(reason),
        (None, None) => Restored::Empty,
        (None, Some(save_point)) => {
            match judge_save_point(store.as_ref(), &session, &schema_file, &save_point)
                .and_then(|_| commit_save_point(store.as_mut(), &election, &save_point))
            {
                Ok(()) => Restored::Lineage {
                    digest: save_point.digest(),
                    stamp: save_point.stamp.clone(),
                    files: save_point.files.clone(),
                },
                Err(reason) => {
                    eprintln!(
                        "{}",
                        serde_json::json!({"state_fault": format!("the handed save point is refused: {reason}")})
                    );
                    Restored::Refused(reason.to_string())
                }
            }
        }
    };

    let wanted = match parse_changes(&opener) {
        Ok(wanted) => wanted,
        Err(why) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("malformed changes in first-door opener: {why}")})
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    // Both doors are poll-driven from here, so the first door stops blocking.
    if lines.stream.set_nonblocking(true).is_err() {
        eprintln!(
            "{}",
            serde_json::json!({"state_fault": "channel would not go non-blocking"})
        );
        return std::process::ExitCode::FAILURE;
    }

    // The preload name stands only where the party that stands this member
    // named one, and that party names it only under a diagnostic binding,
    // per `weaver-state-Spec` section 4. Absence is a serving load, not a
    // fault: the door does not exist and a driver finds nothing to dial.
    let preload = match preload_socket.as_deref().map(stand_preload_name) {
        None => None,
        Some(Some(listener)) => Some(listener),
        Some(None) => return std::process::ExitCode::FAILURE,
    };

    let mut custody = Custody {
        store: store.as_mut(),
        room: &room,
        session: &session,
        schema_file: &schema_file,
        restored,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
        fork: fork::Forking::over(laid.as_ref(), &election),
    };
    if let Some(wanted) = wanted {
        stand_changes(&mut custody, wanted);
    }
    let code = serve(lines, preload, preload_socket, &mut custody);
    // **An unacknowledged part does not outlive the member**, per
    // `weaver-state-Spec` section 3: whatever part still stands at the exit
    // is removed, so a save point whose acknowledgement never came is never
    // published.
    room.clear_parts();
    if let Some(keeping) = custody.keeping.take() {
        keeping.leave();
    }
    code
}

/// **The changes files of this load**, per `weaver-state-Spec` section 3.1:
/// what a crash left behind is landed over the save point by the same code
/// that landed it the first time, and this run's own file stands ready.
/// **Anything that fails refuses the load**, by the `restored` answer, since a
/// load never starts on less without saying so. The outcomes of the operator's
/// rules and of the appends are the ended run's, which has them on its record,
/// so none is held for this one.
fn stand_changes(custody: &mut Custody<'_>, wanted: weaver_state::changes::Wanted) {
    use weaver_state::changes::{Follows, Keeping, Landed};
    let follows = match &custody.restored {
        Restored::Refused(_) => return,
        Restored::Empty => Follows::None,
        Restored::Lineage { digest, .. } => match digest_bytes(digest) {
            Some(digest) => Follows::SavePoint(digest),
            None => return,
        },
    };
    let read = |change: &[u8]| std::str::from_utf8(change).ok().and_then(parse_distillate);
    let mut landed: Option<Landed> = None;
    let store = &mut *custody.store;
    let stood = Keeping::stand(
        custody.room.fd(),
        follows,
        wanted,
        |change| read(change).is_some_and(|line| line.kind == TURN_CLOSED),
        |change| {
            let line = read(change).ok_or("it is no line of the tee's")?;
            store.land(&line).map_err(|fault| format!("{fault:?}"))?;
            let sequence = u64::try_from(line.sequence).unwrap_or_default();
            let count = landed.as_ref().map_or(0, |landed| landed.changes);
            landed = Some(Landed {
                run: line.run,
                changes: count + 1,
                sequence,
            });
            Ok(())
        },
    );
    match stood {
        Ok(keeping) => {
            custody.keeping = Some(keeping);
            custody.landed = landed;
        }
        Err(fault) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("the load is refused: {fault}")})
            );
            custody.unlanded.get_or_insert(fault.to_string());
            custody.restored = Restored::Refused(format!("changes-refused: {fault}"));
        }
    }
}

/// The kind that ends a turn, where a load of a changes file stops.
const TURN_CLOSED: &str = "turn.closed";

/// A digest's thirty-two bytes from its sixty-four lowercase hex digits.
fn digest_bytes(digest: &str) -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    if digest.len() != 64 || !digest.is_ascii() {
        return None;
    }
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&digest[2 * at..2 * at + 2], 16).ok()?;
    }
    Some(bytes)
}

/// **The one rule of a save point's adoption**, per `weaver-state-Spec`
/// section 3 on the operator's rulings of 2026-10-05 and 2026-10-06 on #1:
/// everything the member proves about an image and everything it derives
/// from it, the schema, the position and the index set, is computed on a
/// scratch copy; the live connection is touched exactly once, last; and a
/// failure anywhere leaves the holdings as they stood and the load answers
/// `restored` with the refusal. `judge_save_point` is the proving half of
/// the load's restore, the one restore since the live `restore` ask was
/// retired (the operator's ruling of 2026-10-08 on #99): the image is judged by what it
/// says of itself and never by the stamp alone, its own catalog must be the
/// standing schema and its own last landing the position the stamp claims,
/// so a stamp written to agree cannot carry a foreign image past the schema
/// rule, and a stamp that lies about its position is refused as one that
/// disagrees. `commit_save_point` is the swap, called only once the image
/// is judged.
fn judge_save_point(
    store: &dyn Store,
    session: &str,
    schema_file: &str,
    save_point: &SavePoint,
) -> Result<weaver_state::ImageFacts, &'static str> {
    if save_point.schema_file != schema_file {
        return Err("schema-mismatch");
    }
    // **A save point taken before the store's `turn` table is judged against
    // its stamp as taken** (`weaver-state-Spec` section 4): its stamp names
    // this crate's earlier catalog, the standing one without `turn`, and the
    // image's own catalog must be that one too, below. The adoption then
    // stands `turn` empty.
    let standing = store.schema().map_err(|_| "schema unreadable")?;
    let before_turn = store
        .schema_before_turn()
        .map_err(|_| "schema unreadable")?;
    if schema_digest(&standing) != save_point.schema
        && schema_digest(&before_turn) != save_point.schema
    {
        return Err("schema-mismatch");
    }
    let facts = store
        .judge_image(save_point.image(), session)
        .map_err(|_| "image refused by the engine")?;
    if schema_digest(&facts.schema) != save_point.schema {
        return Err("schema-mismatch");
    }
    let claimed = &save_point.stamp;
    let empty = claimed.run.is_empty() && claimed.sequence == 0 && claimed.turn == 0;
    match &facts.position {
        None if empty => {}
        Some(held) if held == claimed => {}
        _ => return Err("stamp disagrees with the image"),
    }
    Ok(facts)
}

/// The commit half of the rule above: the engine builds the active election
/// on the scratch copy and swaps the finished image in whole, the live
/// connection's one touch.
fn commit_save_point(
    store: &mut dyn Store,
    election: &Election,
    save_point: &SavePoint,
) -> Result<(), &'static str> {
    store
        .adopt(save_point.image(), election)
        .map_err(|_| "image refused by the engine")
}

/// What one standing serves from: the store, the room its save points live
/// in, the session the opener declared, and what the load restored.
struct Custody<'a> {
    store: &'a mut dyn Store,
    room: &'a Room,
    session: &'a str,
    /// `schema-file`, the sha256 of the laid schema the first door's opener
    /// carried, [`weaver_state::save_point::NO_SCHEMA_FILE`] where it carried
    /// none, which every save point this standing takes is stamped with.
    schema_file: &'a str,
    restored: Restored,
    /// The part the last `snapshot` wrote and the harness has not yet
    /// acknowledged: its finished name and its digest. At most one stands,
    /// per `weaver-state-Spec` section 3.
    pending: Option<PendingSavePoint>,
    /// The size past which a `snapshot` writes nothing, per
    /// `weaver-state-Spec` section 3: `SAVE_POINT_BOUND` at every standing,
    /// held here so a test can lower it.
    save_point_bound: u64,
    /// **The first distillate that failed to land since this member stood**,
    /// on the operator's ruling of 2026-10-08 on #99 (N2): a landing that
    /// fails rolls back whole, so the holdings miss state the trace holds,
    /// and a save point taken from them would be published as whole; every
    /// later `snapshot` answers nothing, so no save point of this member's
    /// is taken over a gap.
    unlanded: Option<String>,
    /// **The laid schema's refusal, where it did not stand**: every
    /// `snapshot` answers nothing, so no save point is stamped with a laid
    /// file whose tables the holdings lack.
    schema_refused: Option<String>,
    /// **The one append outcome held unread**, by its record's `run` and
    /// `sequence` (`weaver-state-Spec` section 4): the `append` ask that names
    /// it reads and drops it, and every `state.append` whose outcome is
    /// recorded replaces it, so at most one stands under every election.
    append: Option<(String, i64, weaver_state::AppendOutcome)>,
    /// **What the operator's rules did, held until the harness has recorded
    /// it** (`weaver-state-Spec` section 4): the `filtered` ask answers from
    /// it and drops what the ask acknowledges.
    filter: weaver_state::RuleHolding,
    /// This load's changes files, `None` where the opener asked for none.
    keeping: Option<weaver_state::changes::Keeping<'a>>,
    /// What the load landed from a changes file, for the `restored` answer.
    landed: Option<weaver_state::changes::Landed>,
    /// How many lines of an earlier run are still to come of those a
    /// `landing` announced (`weaver-coordinator-state-contract` section 3).
    landing: u64,
    /// The second set while a fork stands, and what one is made from.
    fork: fork::Forking<'a>,
}

/// **Land one distillate, or say it did not land and remember it** (N2):
/// never silent. A fault of the store goes to standard error as a
/// `state_fault` line, and the first one is held on the custody, so the next
/// `snapshot` refuses. **A distillate the schema refuses is not one**: that
/// is the designed outcome of `weaver-state-Spec` section 3, what the schema
/// does not admit landing nowhere, and it notes nothing and poisons nothing
/// (the #99 area 1 grade). **A declared table's part is the exception**: the
/// install is whole or not at all, so a part the table refuses refuses the
/// install, and the parts before it, landed in their own transactions, are
/// holdings no save point may publish. It is said and held as a failed
/// landing is.
///
/// Answers whether the line landed.
fn land_or_note(custody: &mut Custody<'_>, distillate: &weaver_state::Distillate) -> bool {
    let named = custody.store.append_named(distillate);
    let landed = custody.store.land(distillate);
    // **A changed row's outcome is held for its ask**: landed, the store
    // refused it, or no such append or write is laid. A store that failed
    // under it records none, so its ask answers `no-record`.
    if let Some(named) = named {
        use weaver_state::AppendOutcome;
        let outcome = match (named, &landed) {
            (false, _) => Some(AppendOutcome::UnknownAppend),
            (true, Ok(_)) => Some(AppendOutcome::Landed),
            (true, Err(weaver_state::CustodyFault::LandingRefused(_))) => {
                Some(AppendOutcome::LandingRefused)
            }
            (true, Err(_)) => None,
        };
        if let Some(outcome) = outcome {
            custody.append = Some((distillate.run.clone(), distillate.sequence, outcome));
        }
    }
    let what = match landed {
        // **The rules' outcomes are held and `through` moves only where the
        // landing committed**: a line that failed or was refused records
        // nothing (`state-management-spec-16` TF-RECORD).
        Ok(landings) => {
            if let Ok(sequence) = u64::try_from(distillate.sequence) {
                custody.filter.landed(&distillate.run, sequence, landings);
            }
            return true;
        }
        Err(fault @ weaver_state::CustodyFault::LandingFailed(_)) => {
            format!("a distillate failed to land ({fault:?})")
        }
        Err(fault @ weaver_state::CustodyFault::LandingRefused(_))
            if custody.store.is_table_part(distillate) =>
        {
            format!(
                "a declared table's part was refused at landing, so its install is not whole ({fault:?})"
            )
        }
        Err(_) => return false,
    };
    eprintln!(
        "{}",
        serde_json::json!({"state_fault": format!(
            "{what}; no save point is taken from these holdings"
        )})
    );
    if let Some(keeping) = &mut custody.keeping {
        keeping.stop(what.clone());
    }
    custody.unlanded.get_or_insert(what);
    false
}

/// **An earlier run's lines are announced** (`weaver-state-Spec` section 3.2):
/// the next `count` lines of the channel are that run's, to be landed over the
/// save point this load restored. It is refused where no save point stands,
/// where this load keeps or lands a changes file, and where anything landed
/// before it, since the lines would then stand over something else.
fn begin_landing(custody: &mut Custody<'_>, count: u64) {
    custody.landing = count;
    let why = match (&custody.restored, custody.store.position()) {
        (Restored::Refused(_), _) => return,
        (Restored::Empty, _) => "no save point stands to land them over",
        _ if custody.keeping.is_some() || custody.landed.is_some() => {
            "this load has a changes file of its own"
        }
        (Restored::Lineage { stamp, .. }, Ok(position))
            if position.as_ref() == Some(stamp) || (position.is_none() && stamp.run.is_empty()) =>
        {
            return;
        }
        (_, Ok(_)) => "something landed before them",
        (_, Err(_)) => "the store's position does not read",
    };
    refuse_landing(custody, why);
}

/// **One announced line, landed as it landed the first time.** A line that the
/// schema refuses lands nowhere and is not counted, as when the tee brought it.
/// Anything else that does not land refuses the load.
fn land_handed(custody: &mut Custody<'_>, line: &str) {
    custody.landing -= 1;
    if matches!(custody.restored, Restored::Refused(_)) {
        return;
    }
    let Some(line) = parse_distillate(line) else {
        return refuse_landing(custody, "one is no line of the tee's");
    };
    match custody.store.land(&line) {
        Ok(_) => {
            let changes = custody.landed.as_ref().map_or(0, |landed| landed.changes);
            custody.landed = Some(weaver_state::changes::Landed {
                run: line.run,
                changes: changes + 1,
                sequence: u64::try_from(line.sequence).unwrap_or_default(),
            });
        }
        Err(weaver_state::CustodyFault::LandingRefused(_))
            if !custody.store.is_table_part(&line) => {}
        Err(fault) => refuse_landing(custody, &format!("one does not land: {fault:?}")),
    }
}

/// The load is refused by the `restored` answer, and no save point is taken.
fn refuse_landing(custody: &mut Custody<'_>, why: &str) {
    let why = format!("an earlier run's lines: {why}");
    eprintln!(
        "{}",
        serde_json::json!({"state_fault": format!("the load is refused: {why}")})
    );
    custody.unlanded.get_or_insert(why.clone());
    custody.restored = Restored::Refused(format!("changes-refused: {why}"));
}

/// `{"landing":{"count":N}}` and nothing else, `N` from 1.
fn parse_landing(line: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let frame = value.as_object().filter(|frame| frame.len() == 1)?;
    let body = frame.get("landing")?.as_object()?;
    (body.len() == 1)
        .then(|| body.get("count")?.as_u64().filter(|count| *count > 0))
        .flatten()
}

struct PendingSavePoint {
    ordinal: u64,
    name: String,
    digest: String,
}

/// The member's vector, parsed: the territory and, under a diagnostic
/// binding, the preload name. Any flag refuses, the engine's having retired.
struct StoreVector {
    territory: String,
    preload_socket: Option<String>,
}

impl StoreVector {
    fn parse(arguments: impl Iterator<Item = String>) -> Option<StoreVector> {
        let positional: Vec<String> = arguments.collect();
        if positional.iter().any(|argument| argument.starts_with("--")) {
            return None;
        }
        if positional.is_empty() || positional.len() > 2 {
            return None;
        }
        let mut positional = positional.into_iter();
        Some(StoreVector {
            territory: positional.next()?,
            preload_socket: positional.next(),
        })
    }
}

/// Custody until closure, across the doors this standing carries.
///
/// **One store, one path, one thread.** A distillate arriving on the preload
/// channel lands exactly as one arriving from the tee, which is the mechanism
/// of the contract's indistinguishability claim, and the serve loop reaches
/// both doors by `poll` rather than by a second thread so the store keeps one
/// owner and the landing order is the arrival order.
fn serve(
    mut harness: LineReader<'_>,
    preload_listener: Option<std::os::unix::net::UnixListener>,
    preload_path: Option<String>,
    custody: &mut Custody<'_>,
) -> std::process::ExitCode {
    use std::os::fd::AsFd;

    // The seal and the parked slot, extracted so the parking law is a unit
    // the suite watches, per `state-replay-answers-at-the-seal`.
    let mut parking = ReplayParking::new(preload_listener.is_some());
    // The door stands until a peer is admitted, then the channel stands in
    // its place, and the door stands again when that channel closes: the
    // contract's retry clause reads within a standing, a dead driver's
    // sealless prefix retired by the next opener, so one admitted peer per
    // standing would leave the retry nowhere to arrive.
    let mut listener = preload_listener;
    let mut preload: Option<std::os::unix::net::UnixStream> = None;
    let mut entry_drained = false;
    let mut preload_frames: Vec<u8> = Vec::new();
    let mut preload_opened = false;

    loop {
        // **Frames coalesced into the opener's read drain before the first
        // poll**, because the blocking opener read may have buffered whole
        // lines the socket will never signal again: a shape ask arriving
        // right behind the opener, which is the documented cadence at a
        // run's opening, would otherwise stall until the next traffic.
        if !entry_drained {
            entry_drained = true;
            if drain_harness_lines(&mut harness, custody, &mut parking).is_some() {
                return std::process::ExitCode::SUCCESS;
            }
        }
        let mut fds = Vec::with_capacity(2);
        fds.push(nix::poll::PollFd::new(
            harness.stream.as_fd(),
            nix::poll::PollFlags::POLLIN,
        ));
        if let Some(channel) = &preload {
            fds.push(nix::poll::PollFd::new(
                channel.as_fd(),
                nix::poll::PollFlags::POLLIN,
            ));
        } else if let Some(door) = &listener {
            fds.push(nix::poll::PollFd::new(
                door.as_fd(),
                nix::poll::PollFlags::POLLIN,
            ));
        }
        match nix::poll::poll(&mut fds, nix::poll::PollTimeout::NONE) {
            Ok(_) => {}
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return std::process::ExitCode::SUCCESS,
        }
        let harness_ready = fds[0].revents().is_some_and(|r| !r.is_empty());
        let second_ready = fds.len() > 1 && fds[1].revents().is_some_and(|r| !r.is_empty());
        drop(fds);

        // The preload door first, so a seal landing in the same wakeup as a
        // parked ask answers in that wakeup rather than the next.
        if second_ready {
            if let Some(channel) = preload.as_mut() {
                let mut live = fill_buffer(channel, &mut preload_frames, &mut None);
                while let Some(line) = take_frame(&mut preload_frames) {
                    if !preload_opened {
                        // **The opener's retirement is the one act this path
                        // adds**, per the Spec: the session the opener
                        // declares is the one whose rows retire, in the same
                        // transaction that records it, before any distillate
                        // lands, so re-running a preload replaces the
                        // holdings rather than appending to them and a dead
                        // driver's prefix needs no cleanup act. **A frame
                        // declaring no session is not an opener**. Every
                        // refused opener ends this driver's attempt without
                        // retiring holdings or killing the member. The
                        // dead-driver cleanup below clears buffered traffic
                        // and re-stands the door, keeping parked asks parked.
                        let Some(preload_session) = parse_session(&line).filter(|s| !s.is_empty())
                        else {
                            eprintln!(
                                "{}",
                                serde_json::json!({"state_fault": "missing nonempty session in preload opener"})
                            );
                            live = false;
                            break;
                        };
                        let Some(election) = parse_election(&line) else {
                            eprintln!(
                                "{}",
                                serde_json::json!({"state_fault": "malformed election in preload opener"})
                            );
                            live = false;
                            break;
                        };
                        // **A refused election says which path refused it.**
                        // This door can fail on an election the operator
                        // wrote. Preserve
                        // the diagnosis while the member stays alive for a
                        // retry. The first door prints the same fault before
                        // its startup exit.
                        if let Err(fault) =
                            custody.store.retire_and_index(&preload_session, &election)
                        {
                            eprintln!(
                                "{}",
                                serde_json::json!({"state_fault": format!("{fault:?}")})
                            );
                            live = false;
                            break;
                        }
                        preload_opened = true;
                        continue;
                    }
                    if is_seal(&line) {
                        parking.seal();
                        continue;
                    }
                    if let Some(distillate) = parse_distillate(&line) {
                        land_or_note(custody, &distillate);
                    }
                }
                if !live {
                    // A close without a seal leaves the fact false, which is
                    // the clause's point: the prefix looks like holdings at
                    // rest and must not answer a parked ask. **The door
                    // stands again**, per the contract's retry clause: the
                    // next opener is the cleanup, whether the last close
                    // sealed or died, so the name rebinds and a retry finds
                    // a door rather than a refused dial.
                    preload = None;
                    preload_frames.clear();
                    preload_opened = false;
                    listener = preload_path.as_deref().and_then(stand_preload_name);
                }
            } else if let Some(door) = &listener
                && let Some(channel) = admit_operator(door)
            {
                preload = Some(channel);
                listener = None;
            }
        }

        if harness_ready {
            let live = harness.fill();
            if drain_harness_lines(&mut harness, custody, &mut parking).is_some() {
                return std::process::ExitCode::SUCCESS;
            }
            if !live {
                // Closure is retirement, the holdings standing for the next
                // run. A replay still parked is cleared unanswered with the
                // channel, its answer never owed.
                return std::process::ExitCode::SUCCESS;
            }
        }

        // **The seal is the only fact that answers**, and its view is the
        // seal's position: every distillate received through the seal is in
        // the answer, which holds by construction here because the preload
        // frames of this wakeup landed above before the answer is built.
        for ask in parking.take_ready() {
            if let Some(frame) = sendable(&ask, answer_frame(&ask, custody))
                && !harness.respond(frame.as_bytes())
            {
                return std::process::ExitCode::SUCCESS;
            }
        }
    }
}

/// Drain every whole line the harness buffer holds: distillates land, asks
/// answer against pre-ask holdings, and a replay parks per the parking law.
/// `Some` says the peer stopped reading an answer and the seam retires.
/// Never touches the socket, so a caller draining buffered remainders
/// cannot block on a peer that sent nothing since.
fn drain_harness_lines(
    harness: &mut LineReader<'_>,
    custody: &mut Custody<'_>,
    parking: &mut ReplayParking,
) -> Option<std::process::ExitCode> {
    while let Some(line) = harness.take_line() {
        if let Some(handed) = harness.handed.take() {
            custody.fork.handed = Some(handed);
        }
        if fork::awaits_a_line(custody) {
            if let Some(frame) = fork::land_announced(custody, &line)
                && !harness.respond(frame.as_bytes())
            {
                return Some(std::process::ExitCode::SUCCESS);
            }
            continue;
        }
        if custody.landing > 0 {
            land_handed(custody, &line);
            continue;
        }
        if let Some(count) = parse_landing(&line) {
            begin_landing(custody, count);
            continue;
        }
        if let Some(distillate) = parse_distillate(&line) {
            if fork::takes_line(custody, &distillate) {
                continue;
            }
            // **What landed joins the changes file's queue as it came**, and
            // only that (`weaver-state-Spec` section 3.1).
            if land_or_note(custody, &distillate)
                && let Some(keeping) = &mut custody.keeping
                && !keeping.landed(line.as_bytes(), distillate.kind == TURN_CLOSED)
                && let Some(pending) = custody.pending.take()
            {
                custody.room.discard_part(&pending.name);
                eprintln!(
                    "{}",
                    serde_json::json!({"state_fault": format!(
                        "the save point of ask {} was never acknowledged and too much landed since, so it is given up",
                        pending.ordinal
                    )})
                );
            }
            continue;
        }
        if let Some(ask) = fork::parse(&line) {
            if let Some(frame) = fork::ask(custody, ask)
                && !harness.respond(frame.as_bytes())
            {
                return Some(std::process::ExitCode::SUCCESS);
            }
            continue;
        }
        let Some(ask) = parse_ask(&line) else {
            continue;
        };
        if let Some(answer) = fork::answers(custody, &ask) {
            if let Some(frame) = answer
                && !harness.respond(frame.as_bytes())
            {
                return Some(std::process::ExitCode::SUCCESS);
            }
            continue;
        }
        // **The parked ask steps out of the arrival order**, per the
        // contract's stated exception: a shape, grants or read ask arriving
        // while an ask parks is answered in its own arrival order, against
        // the holdings the stream carried before it, and the replay,
        // identity, and recall asks park where the door stands and no seal
        // has landed, per `weaver-state-Spec` section 4 as of 2026-09-06.
        if parking.parks(&ask) {
            continue;
        }
        if let Some(frame) = sendable(&ask, answer_frame(&ask, custody))
            && !harness.respond(frame.as_bytes())
        {
            return Some(std::process::ExitCode::SUCCESS);
        }
    }
    None
}

/// **The frame that crosses for an ask**, or `None`, the one site the bounds
/// of `weaver-coordinator-state-contract` section 3 are held at, for a parked ask
/// and an immediate one alike.
///
/// A `replay` answer past its bound crosses as its size and the bound, since
/// its asker waits the parked ask's ten minutes and would otherwise read a
/// long conversation as a driver that never sealed. Every other answer past
/// the bound, and a store that cannot answer, is silence the harness's bound
/// converts, said on stderr: custody never invents an answer shape for a
/// fault, and the operator reads why.
fn sendable(ask: &Ask, answered: Result<String, weaver_state::CustodyFault>) -> Option<String> {
    let frame = match answered {
        Ok(frame) => frame,
        Err(fault) => {
            eprintln!("weaver-state: {ask:?} answered nothing: {fault:?}");
            return None;
        }
    };
    let bytes = frame.len();
    if matches!(ask, Ask::Replay) {
        if bytes <= REPLAY_ANSWER_BOUND {
            return Some(frame);
        }
        eprintln!(
            "weaver-state: {ask:?} answered its size alone: {bytes} bytes, past the bound of {REPLAY_ANSWER_BOUND}"
        );
        return Some(weaver_state::render_replay_past_bound(
            bytes,
            REPLAY_ANSWER_BOUND,
        ));
    }
    if bytes <= ANSWER_BOUND {
        return Some(frame);
    }
    eprintln!("weaver-state: {ask:?} answered nothing: the answer is past the bound");
    None
}

/// One ask's answer frame against the holdings as they stand, the one
/// site every ask and the acknowledgement are answered from, so a parked ask answers at the
/// seal through the same path an immediate one does. An `Err` is silence:
/// custody never invents an answer shape for a fault, and the harness's
/// bound converts the silence into the missing answer.
fn answer_frame(
    ask: &Ask,
    custody: &mut Custody<'_>,
) -> Result<String, weaver_state::CustodyFault> {
    use weaver_state::CustodyFault;
    let session = custody.session;
    match ask {
        Ask::Shape => custody
            .store
            .shape(session)
            .map(|shape| render_shape_answer(&shape)),
        Ask::Recall { last_turns } => custody
            .store
            .recall(session, *last_turns)
            .map(|events| render_recall_answer(&events)),
        Ask::Replay => custody
            .store
            .replay(session)
            .map(|events| render_replay_answer(&events)),
        // The boundary is the room's, read through its descriptor, per
        // `weaver-state-Spec` section 4: with the store in memory the room is
        // where custody meets the filesystem.
        Ask::Grants => custody
            .room
            .surface()
            .map(|surface| render_grants_answer(&surface))
            .map_err(|e| CustodyFault::SavePoint(e.to_string())),
        Ask::Identity => custody
            .store
            .identity(session)
            .map(|events| render_identity_answer(&events)),
        // **The snapshot writes a new file and answers its stamp**, per
        // `weaver-state-Spec` section 3: the whole database serialized,
        // stamped with the position of the last distillate landed before this
        // ask and the schema it stands under, written under a finished name
        // only once the write is whole. A write that fails answers nothing
        // and leaves no file under a finished name, and **a save point past
        // the bound answers nothing and leaves no part**, on the operator's
        // ruling of 2026-10-08 that both readers enforce it. An empty store has no
        // position and its stamp names no run and sequence zero.
        Ask::Snapshot { ordinal, files } => {
            // **No save point under a schema that did not stand**: its
            // stamp would name a laid file whose tables the holdings lack.
            // The `restored` ask every run makes already stops the load or
            // the install, and this holds whatever asks a snapshot after.
            if let Some(reason) = &custody.schema_refused {
                return Err(weaver_state::CustodyFault::SavePoint(format!(
                    "the laid schema did not stand ({reason})"
                )));
            }
            // **No save point over holdings that missed a landing** (N2), or
            // that hold a declared table's install in part.
            if let Some(fault) = &custody.unlanded {
                return Err(weaver_state::CustodyFault::SavePoint(format!(
                    "no save point over these holdings, since this member stood: {fault}"
                )));
            }
            // **Nor over a row of `queries` that does not prove**, so a bad
            // row is never saved, whoever asks (section 3).
            if let weaver_state::RowQueries::Refused(row) = custody.store.row_queries() {
                return Err(weaver_state::CustodyFault::SavePoint(format!(
                    "a row of queries does not prove: {}: {}",
                    row.name, row.fault
                )));
            }
            let stamp = custody
                .store
                .position()?
                .unwrap_or(weaver_state::save_point::Stamp {
                    run: String::new(),
                    sequence: 0,
                    turn: 0,
                });
            let schema = custody.store.schema()?;
            let image = custody.store.image()?;
            let save_point = SavePoint::take(
                stamp.clone(),
                &schema,
                custody.schema_file,
                files.clone(),
                image,
            );
            // **Written as a part, the finished name given on the
            // acknowledgement alone**, per `weaver-state-Spec` section 3 on
            // the operator's ruling of 2026-10-06 on #1 (A3.0 item 4): the
            // answer names the finished name the file will take, and a part
            // whose acknowledgement never comes is never published.
            custody.pending = None;
            if let Some(keeping) = &mut custody.keeping {
                keeping.abandoned();
            }
            let name = custody
                .room
                .write_part_within(&save_point, custody.save_point_bound)
                .map_err(|e| CustodyFault::SavePoint(e.to_string()))?;
            let digest = save_point.digest();
            custody.pending = Some(PendingSavePoint {
                ordinal: *ordinal,
                name: name.clone(),
                digest: digest.clone(),
            });
            if let Some(keeping) = &mut custody.keeping {
                keeping.taken();
            }
            Ok(render_snapshot_answer(
                &SavePointAnswer {
                    name,
                    stamp,
                    digest,
                    files: files.clone(),
                },
                *ordinal,
            ))
        }
        // **The acknowledgement gives the part its finished name**: one
        // naming the pending part's ordinal and digest both finishes it and
        // answers the name; any other is answered by nothing and the part is
        // removed, so a finished name is given only once and never to an
        // acknowledgement meant for another exchange (Codex on #94, round
        // 10).
        Ask::Acknowledge { ordinal, digest } => {
            let finished = finish_save_point(custody, *ordinal, digest);
            if let Some(keeping) = &mut custody.keeping {
                match (&finished, digest_bytes(digest)) {
                    (Ok(_), Some(digest)) => keeping.proved(digest),
                    _ => keeping.abandoned(),
                }
            }
            finished
        }
        // What the load restored, held since the opener, per the contract's
        // `restored` ask: answered immediately and parking never.
        // **The queries held as rows are answered as they stand now**, so an
        // install that wrote them asks again and reads its own rows' proof.
        Ask::Restored => Ok(render_restored_answer(
            &custody.restored,
            &custody.store.row_queries(),
            custody.landed.as_ref(),
        )),
        // **The newest write under the key**, per the contract's eighth ask:
        // answered against the holdings the stream carried before it, like
        // `shape`, and parking never.
        Ask::Read { key } => custody
            .store
            .read(session, key)
            .map(|write| render_read_answer(write.as_ref())),
        // **The outcome of the append the ask names**, read once: answered
        // against the holdings the stream carried before it, parking never.
        Ask::Append { run, sequence } => {
            let held = custody.append.take_if(|(held_run, held_sequence, _)| {
                held_run == run && u64::try_from(*held_sequence).ok() == Some(*sequence)
            });
            let answer = match held {
                Some((_, _, outcome)) => outcome.answer(),
                None => serde_json::json!({"refused": "no-record"}),
            };
            Ok(one_line(
                serde_json::json!({"answer": {"append": answer}}).to_string(),
            ))
        }
        // **What the rules landed and refused**, dropped only as the ask
        // acknowledges it: answered against the lines the stream carried
        // before it, parking never.
        Ask::Filtered {
            run,
            ordinal,
            acknowledged,
        } => Ok(one_line(custody.filter.answer(
            run,
            *ordinal,
            *acknowledged,
        ))),
        // **How far behind the drive is** (`weaver-state-Spec` section 3.1),
        // with no figure where the member keeps no changes file.
        Ask::Behind { ordinal } => {
            let mut body = serde_json::json!({"ordinal": ordinal});
            if let Some(keeping) = &custody.keeping {
                body["changes"] = serde_json::json!(waiting(&keeping.behind()));
            }
            Ok(one_line(
                serde_json::json!({"answer": {"behind": body}}).to_string(),
            ))
        }
        // **A named query's answer**, per `weaver-state-Spec` section 4:
        // answered against the holdings the stream carried before it, parking
        // never, its clock started at the member's read of the ask. An
        // answered value carries the query's mark beside it, a refusal none.
        Ask::Query { name, params } => {
            let deadline = std::time::Instant::now() + weaver_state::QUERY_TIME_BOUND;
            custody.store.query(name, params, deadline).map(|answer| {
                one_line(match answer {
                    weaver_state::QueryAnswer::Refused(reason) => {
                        serde_json::json!({"answer": {"query": {"refused": reason}}}).to_string()
                    }
                    weaver_state::QueryAnswer::Answered(value) => match custody.store.mark(name) {
                        Some(origin) => format!(
                            "{{\"answer\":{{\"query\":{value},\"origin\":{}}}}}",
                            serde_json::json!(origin)
                        ),
                        None => format!("{{\"answer\":{{\"query\":{value}}}}}"),
                    },
                })
            })
        }
        // **What a change of a row would do**, answered against the holdings
        // the stream carried before it, changing nothing, parking never.
        Ask::Prepare { name, values } => custody.store.prepare(name, values).map(|answer| {
            one_line(format!(
                "{{\"answer\":{{\"prepare\":{}}}}}",
                answer.answer()
            ))
        }),
        // **The nine tables' rows**, or `bound` past the answer's bound.
        Ask::Tables => custody.store.tables().map(|tables| {
            one_line(match tables {
                Some(value) => format!("{{\"answer\":{{\"tables\":{value}}}}}"),
                None => serde_json::json!({"answer": {"tables": {"refused": "bound"}}}).to_string(),
            })
        }),
    }
}

/// The figure as `show` says it.
fn waiting(behind: &weaver_state::changes::Behind) -> weaver_types::ChangesWaiting {
    weaver_types::ChangesWaiting {
        bytes: behind.bytes,
        count: behind.changes,
        oldest_ms: behind
            .oldest
            .map(|age| u64::try_from(age.as_millis()).unwrap_or(u64::MAX)),
        stopped: behind.stopped.clone(),
    }
}

/// The acknowledgement's own work: the part it names is finished, read back
/// from the drive and compared with the one in memory (`weaver-state-Spec`
/// sections 3 and 3.1).
fn finish_save_point(
    custody: &mut Custody<'_>,
    ordinal: u64,
    digest: &str,
) -> Result<String, weaver_state::CustodyFault> {
    use weaver_state::CustodyFault;
    let Some(pending) = custody.pending.take() else {
        return Err(CustodyFault::SavePoint(
            "an acknowledgement names no part this member holds".into(),
        ));
    };
    if pending.digest != digest || pending.ordinal != ordinal {
        custody.room.discard_part(&pending.name);
        return Err(CustodyFault::SavePoint(format!(
            "the acknowledgement names ask {ordinal} digest {digest} and the part is ask {} digest {}",
            pending.ordinal, pending.digest
        )));
    }
    custody
        .room
        .finish(&pending.name)
        .map_err(|e| CustodyFault::SavePoint(e.to_string()))?;
    custody
        .room
        .prove(&pending.name, &pending.digest)
        .map_err(|e| CustodyFault::SavePoint(e.to_string()))?;
    Ok(render_finished_answer(&pending.name, pending.ordinal))
}

/// **An answer is one line**: the harness reads the seam by lines, so a frame
/// that does not end in its line feed is never read, the wait runs out and
/// the leg retires (`weaver-coordinator-state-contract` section 2). The shape,
/// read and other renderers end their own frames; the `append`, `filtered`,
/// `tables` and `query` arms end theirs here.
fn one_line(mut frame: String) -> String {
    frame.push('\n');
    frame
}

/// **The parking law, one unit**, per `weaver-coordinator-state-contract`
/// section 2 and `weaver-state-Spec` section 4's
/// `state-replay-answers-at-the-seal`: on a member standing with the
/// preload door, a replay ask parks until a seal has landed, whatever the
/// transport is doing, and the seal is a per-standing fact nothing sets
/// back. **The identity and recall asks park on the same fact**, as of
/// 2026-09-06 per issue #432: a session standing from a preloaded record
/// asks for its prefix and its conversation at the enter, before the
/// driver has sealed, and each answers at the seal in arrival order. At
/// most one replay parks, a second replacing the first, the replaced ask
/// cleared unanswered because its asker's bound already converted it, and
/// the replacement rule reaches the replay alone. Where no door stands, an
/// ask answers immediately like its siblings.
struct ReplayParking {
    door_stands: bool,
    sealed: bool,
    parked: Vec<Ask>,
}

impl ReplayParking {
    fn new(door_stands: bool) -> Self {
        ReplayParking {
            door_stands,
            sealed: false,
            parked: Vec::new(),
        }
    }

    /// An ask arrives: `true` says it parks and `false` says it answers
    /// now. Only the replay, identity, and recall asks park, the shape,
    /// grants and read asks answering against pre-ask holdings whatever
    /// stands.
    fn parks(&mut self, ask: &Ask) -> bool {
        let parkable = matches!(ask, Ask::Replay | Ask::Identity | Ask::Recall { .. });
        if !parkable || !self.door_stands || self.sealed {
            return false;
        }
        if matches!(ask, Ask::Replay) {
            self.parked.retain(|held| !matches!(held, Ask::Replay));
        }
        self.parked.push(ask.clone());
        true
    }

    /// The seal lands. Nothing sets it back.
    fn seal(&mut self) {
        self.sealed = true;
    }

    /// The parked asks ready to answer, in arrival order, clearing the slots
    /// when they are: the seal is the only fact that answers.
    fn take_ready(&mut self) -> Vec<Ask> {
        if self.sealed {
            return std::mem::take(&mut self.parked);
        }
        Vec::new()
    }
}

/// Pop one buffered frame, or nothing where no whole frame is held. Never
/// touches a socket, so a caller draining frames cannot block on a peer that
/// stopped mid frame.
fn take_frame(buffer: &mut Vec<u8>) -> Option<String> {
    let position = buffer.iter().position(|&b| b == b'\n')?;
    let line: Vec<u8> = buffer.drain(..=position).collect();
    Some(String::from_utf8_lossy(&line[..line.len() - 1]).into_owned())
}

/// Read whatever the socket has ready into the buffer. `false` says the
/// channel is done, by close or by fault or by a frame past the bound, which
/// the serve loop reads as the end of that door. The stream is non-blocking
/// by the time this runs, so `WouldBlock` is the ordinary answer and says
/// only that this wakeup is spent.
///
/// **A descriptor that came with the bytes goes to `handed`**, the newest one
/// where more came: only a `fork` ask brings one (`weaver-state-Spec` section
/// 3.3), and every other is closed.
fn fill_buffer(
    stream: &mut std::os::unix::net::UnixStream,
    buffer: &mut Vec<u8>,
    handed: &mut Option<std::os::fd::OwnedFd>,
) -> bool {
    loop {
        if buffer.len() > LineReader::FRAME_BOUND {
            return false;
        }
        let mut chunk = [0u8; 65536];
        match receive(stream, &mut chunk, handed) {
            Ok(0) => return false,
            // **The bound is one frame's, not the wakeup's**: a read that ends
            // a frame gives the caller its frames, and the next wakeup reads
            // on. So a peer that writes faster than this process lands never
            // fills the buffer with whole frames.
            Ok(n) => {
                let ends = chunk[..n].iter().position(|&byte| byte == b'\n');
                let held = buffer.len();
                buffer.extend_from_slice(&chunk[..n]);
                if let Some(at) = ends {
                    return held + at <= LineReader::FRAME_BOUND;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return true,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
}

/// Read what the socket has, and take a descriptor that came with it.
fn receive(
    stream: &std::os::unix::net::UnixStream,
    chunk: &mut [u8],
    handed: &mut Option<std::os::fd::OwnedFd>,
) -> std::io::Result<usize> {
    use nix::sys::socket::{ControlMessageOwned, MsgFlags, recvmsg};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let mut room = nix::cmsg_space!([std::os::fd::RawFd; 1]);
    let mut into = [std::io::IoSliceMut::new(chunk)];
    let got = recvmsg::<()>(
        stream.as_raw_fd(),
        &mut into,
        Some(&mut room),
        MsgFlags::MSG_CMSG_CLOEXEC,
    )?;
    for control in got.cmsgs()? {
        if let ControlMessageOwned::ScmRights(numbers) = control {
            for number in numbers {
                // SAFETY: the kernel put the number into this process with this
                // message, and nothing else has it.
                *handed = Some(unsafe { OwnedFd::from_raw_fd(number) });
            }
        }
    }
    Ok(got.bytes)
}

/// A process umask held for one bind and restored on every path out.
///
/// The gate carries the same type for the same reason, per
/// `weaver-gate-Spec` section 3: a Unix socket's mode comes from the umask at
/// creation, and setting it afterwards leaves the name live at whatever was
/// inherited. Serialized on the one process umask, so two binds cannot
/// interleave their save and restore.
struct PreloadUmask {
    previous: nix::sys::stat::Mode,
    _serialized: PreloadSerialized,
}

static PRELOAD_UMASK: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    /// Whether this thread already holds [`PRELOAD_UMASK`].
    ///
    /// **The mutex is not reentrant, and the guard alone does not make it
    /// so.** A caller that holds it and then does anything taking it again
    /// waits on itself, with no second party involved and no deadlock
    /// detector to say so. The lock serializes threads, and a thread cannot
    /// interleave with itself, so a nested acquire on the holding thread is
    /// a no-op. `weaver-gate-Spec` section 3 argues the same shape for the
    /// gate's guard.
    static PRELOAD_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The umask lock, held for a scope, reentrant within one thread.
///
/// `None` inside means the outer holder on this thread releases it. The
/// umask nests correctly regardless, each guard restoring what it found in
/// LIFO order.
struct PreloadSerialized(Option<std::sync::MutexGuard<'static, ()>>);

impl PreloadSerialized {
    fn acquire() -> Self {
        if PRELOAD_HELD.with(std::cell::Cell::get) {
            return PreloadSerialized(None);
        }
        // A poisoned lock still hands back the guard: the umask is restored
        // on every path out including a panic, so the value behind it is
        // sound whatever happened to the thread that held it last.
        let guard = PRELOAD_UMASK
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        PRELOAD_HELD.with(|held| held.set(true));
        PreloadSerialized(Some(guard))
    }
}

impl Drop for PreloadSerialized {
    fn drop(&mut self) {
        if self.0.is_some() {
            PRELOAD_HELD.with(|held| held.set(false));
        }
    }
}

/// Runs `work` with the process umask held, for a caller that must read or
/// set it around this module's own use.
///
/// **Exposed to this crate's tests because the resource is the process's.** A
/// test reading the ambient umask, or electing a known one so a mode
/// assertion is not vacuous, races the bind's own guard otherwise.
// Test-only hook kept here (#118): beside the preload guard it holds.
#[cfg(test)]
fn with_umask_held<T>(work: impl FnOnce() -> T) -> T {
    let _serialized = PreloadSerialized::acquire();
    work()
}

impl PreloadUmask {
    /// Deny every bit to group and other, so the name lands at `0700`.
    fn deny_all_but_owner() -> Self {
        let serialized = PreloadSerialized::acquire();
        PreloadUmask {
            previous: nix::sys::stat::umask(
                nix::sys::stat::Mode::S_IRWXG | nix::sys::stat::Mode::S_IRWXO,
            ),
            _serialized: serialized,
        }
    }
}

impl Drop for PreloadUmask {
    fn drop(&mut self) {
        nix::sys::stat::umask(self.previous);
    }
}

/// Bind the preload name and listen, without waiting for a peer. The door
/// stands from the load so a driver dialing early finds it, and the accept
/// happens in the serve loop beside the first door's traffic.
fn stand_preload_name(path: &str) -> Option<std::os::unix::net::UnixListener> {
    let _ = std::fs::remove_file(path);
    // **The mode is elected in the creating call**, the reasoning of
    // `weaver-gate-Spec` section 3 applied to this door. `bind` sets none, so
    // the name would land at `0777 & ~umask` and the boundary's permissions
    // would be whatever umask this process inherited - `0777` on one box and
    // `0775` on another from one build, on 2026-08-28.
    //
    // **`0700` here rather than the gate's `0770`**, because the accept below
    // admits `uid() == 0` and no one else, so there is no group to reach the
    // door and a mode granting one would describe an access this door does
    // not offer. The credential check is the lock that decides; this is the
    // one that stops a stranger arriving at it.
    //
    // Held across the bind rather than set on the path afterwards, for the
    // reason the gate states: a mode set after `bind` leaves the name live at
    // the inherited mode in between, races a path an unprivileged process may
    // be able to swap, and on failure leaves a file behind.
    //
    // conforms: state-preload-door-states-its-mode
    let listener = {
        let _mask = PreloadUmask::deny_all_but_owner();
        std::os::unix::net::UnixListener::bind(path)
    };
    match listener {
        Ok(listener) => {
            if listener.set_nonblocking(true).is_err() {
                let _ = std::fs::remove_file(path);
                return None;
            }
            Some(listener)
        }
        Err(error) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("preload name unavailable: {error}")})
            );
            None
        }
    }
}

/// **This member's one credential judgment**, per `weaver-state-Spec`
/// section 4 as ruled 2026-08-26: this accept admits the operator principal
/// and refuses every other peer before any byte is read, the agent's among
/// them and no longer knowable by number, the vector having dropped the
/// agent's uid with the first door's judgment. The operator principal is
/// root today, the identity the driver runs as over the operator's own
/// storage, per `weaver-analysis-state-contract`.
fn admit_operator(
    listener: &std::os::unix::net::UnixListener,
) -> Option<std::os::unix::net::UnixStream> {
    let (channel, _address) = listener.accept().ok()?;
    match nix::sys::socket::getsockopt(&channel, nix::sys::socket::sockopt::PeerCredentials) {
        Ok(credentials) if credentials.uid() == 0 => {
            if channel.set_nonblocking(true).is_err() {
                return None;
            }
            Some(channel)
        }
        Ok(_) => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "state_fault": "preload dial refused: only the operator principal preloads"
                })
            );
            None
        }
        Err(error) => {
            eprintln!(
                "{}",
                serde_json::json!({"state_fault": format!("credential read failed: {error}")})
            );
            None
        }
    }
}

/// Whether a preload frame is the seal: one empty frame after the last
/// distillate, per `weaver-analysis-state-contract` section 2. Empty means
/// an empty JSON object, which is what distinguishes a seal from a blank
/// line a sender's framing left behind.
fn is_seal(line: &str) -> bool {
    match serde_json::from_str::<serde_json::Value>(line) {
        Ok(serde_json::Value::Object(members)) => members.is_empty(),
        _ => false,
    }
}

/// The session the opener names, per the contract's `election` term as
/// amended 2026-08-20. Absent where the frame does not parse or carries no
/// session, which the caller reads as the empty session.
fn parse_session(line: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(value.get("session")?.as_str()?.to_string())
}

/// **The laid schema the opener carries**, per `weaver-trace-Spec` section 11
/// and `weaver-coordinator-state-contract` section 2: the member `schema`, an
/// object holding `sha256` and `bytes`, the file's bytes as one JSON string.
/// Answers `None` where the opener names no schema, and refuses a member
/// present in another shape.
struct LaidSchema {
    sha256: String,
    bytes: String,
}

fn parse_laid_schema(line: &str) -> Result<Option<LaidSchema>, &'static str> {
    let value: serde_json::Value =
        serde_json::from_str(line).map_err(|_| "the opener does not parse")?;
    let Some(schema) = value.get("schema") else {
        return Ok(None);
    };
    let members = schema.as_object().ok_or("schema is not an object")?;
    if members.len() != 2 {
        return Err("schema does not carry exactly sha256 and bytes");
    }
    let sha256 = members
        .get("sha256")
        .and_then(|v| v.as_str())
        .ok_or("schema's sha256 is not a string")?;
    let bytes = members
        .get("bytes")
        .and_then(|v| v.as_str())
        .ok_or("schema's bytes is not a string")?;
    Ok(Some(LaidSchema {
        sha256: sha256.to_string(),
        bytes: bytes.to_string(),
    }))
}

/// **What the opener asks of the changes file**, per `weaver-state-Spec`
/// section 3.1: the member `changes`, an object holding `land` and `keep`, each
/// true or false. An opener that names none asks for neither, and the member
/// touches no changes file.
fn parse_changes(line: &str) -> Result<Option<weaver_state::changes::Wanted>, &'static str> {
    let value: serde_json::Value =
        serde_json::from_str(line).map_err(|_| "the opener does not parse")?;
    let Some(changes) = value.get("changes") else {
        return Ok(None);
    };
    let members = changes.as_object().ok_or("changes is not an object")?;
    let said = |name: &str| members.get(name).and_then(serde_json::Value::as_bool);
    match (members.len(), said("land"), said("keep")) {
        (2, Some(land), Some(keep)) => Ok(Some(weaver_state::changes::Wanted { land, keep })),
        _ => Err("changes does not carry exactly land and keep, each true or false"),
    }
}

/// Why the laid schema did not stand: the `restored` refusal it answers, or
/// a store that failed, on which the member exits.
#[derive(Debug, PartialEq, Eq)]
enum LaidFault {
    Refused(String),
    Store(String),
}

/// **Stand the laid schema the opener carried**, per `weaver-state-Spec`
/// section 3: its bytes digest to its sha256 and parse by the floor's schema
/// grammar, then the store proves its queries and stands its tables. Answers
/// the `restored` refusal where it does not stand, said on standard error,
/// and the store's fault where the store failed under it.
fn stand_laid_schema(store: &mut dyn Store, laid: &LaidSchema) -> Result<(), LaidFault> {
    use sha2::Digest;
    let refuse = |reason: String, fault: String| {
        eprintln!(
            "{}",
            serde_json::json!({"state_fault": format!("the laid schema does not stand: {fault}")})
        );
        Err(LaidFault::Refused(reason))
    };
    let digest = sha2::Sha256::digest(laid.bytes.as_bytes());
    let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    if digest != laid.sha256 {
        return refuse(
            "schema-refused: file".into(),
            "its bytes do not digest to its sha256".into(),
        );
    }
    let schema = match weaver_types::parse_schema(laid.bytes.as_bytes()) {
        Ok(schema) => schema,
        Err(e) => {
            return refuse(
                "schema-refused: file".into(),
                format!("its grammar refuses it: {e:?}"),
            );
        }
    };
    match store.stand_schema(&schema) {
        Ok(()) => Ok(()),
        Err(weaver_state::SchemaRefusal::Store { fault }) => Err(LaidFault::Store(fault)),
        Err(refusal) => {
            let fault = match &refusal {
                weaver_state::SchemaRefusal::Table { name, fault } => {
                    format!("table {name}: {fault}")
                }
                weaver_state::SchemaRefusal::Query { name, fault } => {
                    format!("query {name}: {fault}")
                }
                weaver_state::SchemaRefusal::Append { name, fault } => {
                    format!("append {name}: {fault}")
                }
                weaver_state::SchemaRefusal::Write { name, fault } => {
                    format!("write {name}: {fault}")
                }
                weaver_state::SchemaRefusal::Rule { name, fault } => {
                    format!("rule {name}: {fault}")
                }
                weaver_state::SchemaRefusal::Store { fault } => fault.clone(),
            };
            refuse(refusal.reason(), fault)
        }
    }
}

/// The opener carries the whole election, per harness-state contract section 2.
/// Missing or mistyped members refuse the whole parse. Explicit empty keys or
/// paths remain valid; neither absence nor malformed content stands for them.
fn parse_election(line: &str) -> Option<Election> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let election = value.get("election")?;
    let all_kinds = election.get("all_kinds")?.as_bool()?;
    let keys = election
        .get("keys")?
        .as_array()?
        .iter()
        .map(|entry| {
            let kind = entry.get("kind")?.as_str()?.to_string();
            let paths = entry
                .get("paths")?
                .as_array()?
                .iter()
                .map(|path| path.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?;
            Some((kind, paths))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Election { all_kinds, keys })
}

/// Newline-delimited reading over the stream, per the seam's provisional
/// JSON encoding.
struct LineReader<'a> {
    stream: &'a mut std::os::unix::net::UnixStream,
    buffer: Vec<u8>,
    /// The descriptor that came with the bytes last read, until its line is.
    handed: Option<std::os::fd::OwnedFd>,
}

impl<'a> LineReader<'a> {
    fn new(stream: &'a mut std::os::unix::net::UnixStream) -> Self {
        LineReader {
            stream,
            buffer: Vec::new(),
            handed: None,
        }
    }

    /// One frame larger than the bound is not the seam's traffic, and the
    /// custodian answers it as closure rather than growing without bound:
    /// the peer holds a credential, not a license to exhaust this process.
    const FRAME_BOUND: usize = 8 * 1024 * 1024;

    /// Write one answer frame back on the channel, whole inside the write
    /// bound or reporting the seam broken: the serve direction's one write
    /// site, used only when asked, per the contract. The wait rides a poll
    /// deadline because a blocking write against a peer that stopped
    /// reading would wedge custody for the session's life.
    fn respond(&mut self, bytes: &[u8]) -> bool {
        use std::io::Write;
        use std::os::fd::AsFd;
        let deadline = std::time::Instant::now()
            + std::time::Duration::from_millis(u64::from(RESPOND_WAIT_MS));
        let mut sent = 0;
        while sent < bytes.len() {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let wait = remaining.as_millis().min(u128::from(u16::MAX)) as u16;
            let mut fds = [nix::poll::PollFd::new(
                self.stream.as_fd(),
                nix::poll::PollFlags::POLLOUT,
            )];
            match nix::poll::poll(&mut fds, wait) {
                Ok(0) => return false,
                Ok(_) => {}
                Err(nix::errno::Errno::EINTR) => continue,
                Err(_) => return false,
            }
            match self.stream.write(&bytes[sent..]) {
                Ok(0) => return false,
                Ok(count) => sent += count,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
        true
    }

    fn take_line(&mut self) -> Option<String> {
        take_frame(&mut self.buffer)
    }

    fn fill(&mut self) -> bool {
        fill_buffer(self.stream, &mut self.buffer, &mut self.handed)
    }

    fn next_line(&mut self) -> Option<String> {
        loop {
            if let Some(position) = self.buffer.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buffer.drain(..=position).collect();
                let text = String::from_utf8_lossy(&line[..line.len() - 1]).into_owned();
                return Some(text);
            }
            if self.buffer.len() > Self::FRAME_BOUND {
                return None;
            }
            let mut chunk = [0u8; 65536];
            match self.stream.read(&mut chunk) {
                Ok(0) | Err(_) => return None,
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
            }
        }
    }
}

#[cfg(test)]
mod run_lock_tests;

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "sqlite"))]
mod preload_door;
