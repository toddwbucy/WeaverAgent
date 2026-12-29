use super::*;

use std::os::fd::AsFd;

struct Room {
    path: std::path::PathBuf,
    dir: std::fs::File,
}

impl Room {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "weaver-state-keeping-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir(&path).expect("room");
        let dir = std::fs::File::open(&path).expect("open room");
        Self { path, dir }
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

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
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
    run.landed(b"half", false);
    run.leave();
    assert!(room.names().is_empty());

    let mut run = stand(&room, SERVING, &mut landed);
    for (change, ends) in [("one", false), ("end", true), ("half", false)] {
        run.landed(change.as_bytes(), ends);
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
    run.landed(b"end", true);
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
    let room = Room::new("refused");
    let mut landed = Vec::new();
    let mut run = stand(&room, SERVING, &mut landed);
    let blocked = room.path.join("changes-1");
    std::fs::create_dir(&blocked).expect("a folder in its place");
    run.landed(b"one", false);
    let why = run.behind().stopped.expect("it stopped");
    assert!(why.contains("changes-1"), "{why}");
    std::fs::remove_dir(&blocked).expect("removes");
    run.landed(b"end", true);
    assert!(room.names().is_empty(), "nothing over a hole");
    run.taken();
    run.proved([7; 32]);
    assert_eq!(run.behind().stopped, None);
    run.landed(b"end", true);
    run.leave();
    assert_eq!(room.names(), ["changes-1"]);
    let file = read(room.dir.as_fd(), "changes-1")
        .expect("reads")
        .expect("stands");
    assert_eq!(file.follows, Follows::SavePoint([7; 32]));
}
