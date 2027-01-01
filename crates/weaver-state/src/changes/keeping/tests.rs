use super::*;
use crate::scratch::Scratch;

use std::os::fd::AsFd;

struct Room {
    path: std::path::PathBuf,
    dir: std::fs::File,
    _folder: Scratch,
}

impl Room {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "weaver-state-keeping-{name}-{}",
            std::process::id()
        ));
        let folder = Scratch(path.clone());
        std::fs::create_dir(&path).expect("room");
        let dir = std::fs::File::open(&path).expect("open room");
        Self {
            path,
            dir,
            _folder: folder,
        }
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.path)
            .expect("lists")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("utf8")
            })
            .collect();
        names.sort();
        names
    }
}

fn stand<'a>(room: &'a Room, wanted: Wanted, landed: &mut Vec<Vec<u8>>) -> Keeping<'a> {
    Keeping::stand(
        room.dir.as_fd(),
        Follows::None,
        wanted,
        |change| change == b"end",
        |change| {
            landed.push(change.to_vec());
            Ok(())
        },
    )
    .expect("stands")
}

const SERVING: Wanted = Wanted {
    land: true,
    keep: true,
};

/// **A run that ends between two turns leaves its file, and one whose file
/// holds no finished turn removes it**, since no load would land any of it.
/// A half turn after a finished one is cut at the next load. Perturbation:
/// remove the file at every end, and a forced unload that took no save point
/// has lost its turns.
#[test]
fn an_end_keeps_a_file_that_holds_a_finished_turn_alone() {
    let room = Room::new("end");
    let mut landed = Vec::new();
    let mut run = stand(&room, SERVING, &mut landed);
    assert!(run.landed(b"half", false));
    run.leave();
    assert!(room.names().is_empty());

    let mut run = stand(&room, SERVING, &mut landed);
    for (change, ends) in [("one", false), ("end", true), ("half", false)] {
        assert!(run.landed(change.as_bytes(), ends));
    }
    run.leave();
    assert_eq!(room.names(), ["changes-1"]);
    assert!(landed.is_empty());

    // The next run changes nothing, and the file still holds the turn.
    let run = stand(&room, SERVING, &mut landed);
    assert_eq!(landed, [b"one".to_vec(), b"end".to_vec()]);
    run.leave();
    assert_eq!(room.names(), ["changes-1"]);
}

/// **A file whose making was cut off is cleared and never read, and names of
/// another spelling are not the member's.** Perturbation: read every name that
/// begins so, and the one with a zero before its number is taken for the
/// newest.
#[test]
fn a_file_cut_off_in_its_making_is_cleared() {
    let room = Room::new("made");
    for name in [".new-changes-4", "changes-07", "changes-", "changes-x"] {
        std::fs::write(room.path.join(name), b"half a header").expect("writes");
    }
    let mut landed = Vec::new();
    let mut run = stand(&room, SERVING, &mut landed);
    assert!(run.landed(b"end", true));
    run.leave();
    assert_eq!(
        room.names(),
        ["changes-", "changes-07", "changes-1", "changes-x"]
    );
}

/// **A drive that refuses the file costs the run nothing but the file**: the
/// change is not queued, the reason is said, and a proved save point begins a
/// file again. Perturbation: begin again at each change, and a file with a hole
/// stands once the drive takes one.
#[test]
fn a_file_that_cannot_be_begun_stops_the_writing_until_a_save_point() {
    use std::os::unix::fs::PermissionsExt;
    let room = Room::new("refused");
    let writable = |mode| {
        std::fs::set_permissions(&room.path, std::fs::Permissions::from_mode(mode)).expect("sets")
    };
    let mut landed = Vec::new();
    writable(0o500);
    let mut run = stand(&room, SERVING, &mut landed);
    assert!(run.landed(b"one", false));
    let why = run.behind().stopped.expect("it stopped");
    assert!(why.contains("changes-1"), "{why}");
    writable(0o700);
    assert!(run.landed(b"end", true));
    assert!(room.names().is_empty(), "nothing over a hole");
    run.taken();
    run.proved([7; 32]);
    assert_eq!(run.behind().stopped, None);
    assert!(run.landed(b"end", true));
    run.leave();
    assert_eq!(room.names(), ["changes-1"]);
    let file = read(room.dir.as_fd(), "changes-1")
        .expect("reads")
        .expect("stands");
    assert_eq!(file.follows, Follows::SavePoint([7; 32]));
}

/// **What is held for a save point that is never acknowledged has a bound**
/// (`weaver-state-Spec` section 3.1): past it the save point is given up,
/// said once by the answer, and the run's own file goes on with every change,
/// so the next load lands them all. An acknowledgement that comes in time
/// finds each change that landed since. Perturbation: hold without a bound,
/// and no change ever answers that the save point is given up.
#[test]
fn a_save_point_never_acknowledged_is_given_up_at_the_bound() {
    let room = Room::new("since");
    let mut landed = Vec::new();
    let mut run = stand(&room, SERVING, &mut landed);
    run.since_bound = 8;
    assert!(run.landed(b"one", false));
    run.taken();
    assert!(run.landed(b"four", false));
    assert!(run.landed(b"four", false), "at the bound");
    assert!(!run.landed(b"x", false), "past it");
    assert!(run.since.is_none(), "nothing is held any more");
    assert!(run.landed(b"end", true), "said once");
    run.leave();
    assert_eq!(room.names(), ["changes-1"]);
    let mut landed = Vec::new();
    let mut run = stand(&room, SERVING, &mut landed);
    assert_eq!(landed, [&b"one"[..], b"four", b"four", b"x", b"end"]);
    // The next one is counted from nothing.
    run.since_bound = 8;
    run.taken();
    assert!(run.landed(b"end", true));
    run.proved([7; 32]);
    run.leave();
    assert_eq!(room.names(), ["changes-2"]);
}

/// **No question waits on the making of the run's file** (`weaver-state-Spec`
/// section 3.1): on a drive whose every sync is slow, the file is made while
/// the load is still unanswered, and the first change, the `load` event that
/// the `grants` ask stands behind, waits for no sync at all. Perturbation:
/// make the file at the first change, as before 2026-12-30, and that change
/// waits for two.
#[test]
fn the_first_change_waits_for_no_sync_of_a_slow_drive() {
    let slow = Duration::from_millis(300);
    let room = Room::new("slow");
    super::super::SYNCS.set((0, slow));
    let began = Instant::now();
    let mut run = stand(&room, SERVING, &mut Vec::new());
    let (made, _) = super::super::SYNCS.get();
    assert_eq!(made, 2, "the file and its name are on the drive");
    assert!(began.elapsed() >= 2 * slow);
    assert_eq!(room.names(), ["changes-1"]);

    let began = Instant::now();
    assert!(run.landed(b"load", false));
    assert!(began.elapsed() < slow, "{:?}", began.elapsed());
    assert_eq!(super::super::SYNCS.get().0, made);

    // A run that ended with no turn leaves no file behind.
    super::super::SYNCS.set((0, Duration::ZERO));
    run.leave();
    assert!(room.names().is_empty());
    stand(&room, SERVING, &mut Vec::new()).leave();
    assert!(room.names().is_empty(), "nor one that changed nothing");
}

/// **A save point taken while the agent runs, and the change after it, wait
/// for no sync either** (#1063), and the member's end finds the older file gone
/// and the new one whole. Perturbation: make the file, or remove the older
/// ones, on this thread, and the syncs are counted here.
#[test]
fn a_save_and_the_change_after_it_wait_for_no_sync_of_a_slow_drive() {
    let room = Room::new("slow-save");
    let mut run = stand(&room, SERVING, &mut Vec::new());
    assert!(run.landed(b"one", false));
    assert!(run.landed(b"end", true));
    super::super::SYNCS.set((0, Duration::from_millis(300)));
    for digest in [[7; 32], [8; 32]] {
        run.taken();
        run.proved(digest);
        assert!(run.landed(b"two", false));
        assert!(run.landed(b"end", true));
    }
    let (waited, _) = super::super::SYNCS.get();
    super::super::SYNCS.set((0, Duration::ZERO));
    assert_eq!(waited, 0);
    run.leave();
    assert_eq!(room.names(), ["changes-3"]);
    let mut landed = Vec::new();
    Keeping::stand(
        room.dir.as_fd(),
        Follows::SavePoint([8; 32]),
        SERVING,
        |change| change == b"end",
        |change| {
            landed.push(change.to_vec());
            Ok(())
        },
    )
    .expect("stands")
    .leave();
    assert_eq!(landed, [&b"two"[..], b"end"]);
}

/// **A file that the writer's thread cannot make stops the writing and says
/// why**, as one that a load cannot make does. Perturbation: let the thread end
/// without a word, and the changes wait for a writer that is gone.
#[test]
fn a_file_that_the_thread_cannot_make_stops_the_writing() {
    let room = Room::new("thread-refused");
    let mut run = stand(&room, SERVING, &mut Vec::new());
    assert!(run.landed(b"end", true));
    run.taken();
    std::fs::write(room.path.join("changes-2"), b"another's").expect("writes");
    run.proved([7; 32]);
    assert!(run.landed(b"end", true));
    assert!(!run.drain(Instant::now() + Duration::from_secs(20)));
    let why = run.behind().stopped.expect("it stopped");
    assert!(why.contains("changes-2: name:"), "{why}");
    run.leave();
    assert_eq!(room.names(), ["changes-2"], "the older file alone is gone");
}
