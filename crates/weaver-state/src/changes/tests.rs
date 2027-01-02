use super::*;
use crate::scratch::Scratch;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// How long a gate holds before it opens by itself, so that a broken writer
/// fails a test and never hangs it.
const GATE: Duration = Duration::from_secs(20);
const SOON: Duration = Duration::from_secs(10);
const NAME: &str = "state.changes";

struct Room {
    path: PathBuf,
    dir: File,
    _folder: Scratch,
}

impl Room {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "weaver-state-changes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let folder = Scratch(path.clone());
        std::fs::create_dir(&path).expect("room");
        let dir = File::open(&path).expect("open room");
        Self {
            path,
            dir,
            _folder: folder,
        }
    }

    fn fd(&self) -> BorrowedFd<'_> {
        self.dir.as_fd()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

type Hook = Box<dyn FnMut() -> std::io::Result<()> + Send>;

/// A real file with a hook before each write and each sync.
struct Scripted {
    file: File,
    on_write: Hook,
    on_sync: Hook,
    gone: Arc<AtomicBool>,
}

impl Drive for Scripted {
    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        (self.on_write)()?;
        Write::write_all(&mut self.file, bytes)
    }

    fn sync(&mut self) -> std::io::Result<()> {
        (self.on_sync)()?;
        self.file.sync_data()
    }

    fn mark(&mut self, at: u64) -> std::io::Result<()> {
        self.file.mark(at)
    }
}

impl Drop for Scripted {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::SeqCst);
    }
}

fn scripted(room: &Room, on_write: Hook, on_sync: Hook) -> (ChangesWriter, Arc<AtomicBool>) {
    let gone = Arc::new(AtomicBool::new(false));
    let theirs = Arc::clone(&gone);
    let writer = ChangesWriter::begin_through(room.fd(), NAME, Follows::None, |file| Scripted {
        file,
        on_write,
        on_sync,
        gone: theirs,
    })
    .expect("begins");
    (writer, gone)
}

fn fine() -> Hook {
    Box::new(|| Ok(()))
}

/// The test's side of a drive whose first sync waits to be released.
struct Gate {
    entered: Receiver<()>,
    release: Sender<()>,
    syncs: Arc<AtomicUsize>,
}

fn gated(room: &Room) -> (ChangesWriter, Gate, Arc<AtomicBool>) {
    let (entered_tx, entered) = channel();
    let (release, release_rx) = channel::<()>();
    let syncs = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&syncs);
    let on_sync: Hook = Box::new(move || {
        if count.fetch_add(1, Ordering::SeqCst) == 0 {
            let _ = entered_tx.send(());
            let _ = release_rx.recv_timeout(GATE);
        }
        Ok(())
    });
    let (writer, gone) = scripted(room, fine(), on_sync);
    let gate = Gate {
        entered,
        release,
        syncs,
    };
    (writer, gate, gone)
}

fn everything(room: &Room, name: &str) -> Result<(Vec<Change>, bool), ChangesFault> {
    let mut file = read(room.fd(), name)?.expect("the file stands");
    let mut changes = Vec::new();
    while let Some(change) = file.next_change()? {
        changes.push(change);
    }
    Ok((changes, file.torn()))
}

fn bytes_of(changes: &[Change]) -> Vec<Vec<u8>> {
    changes.iter().map(|change| change.bytes.clone()).collect()
}

/// Write the changes through the real drive and answer the file's bytes.
fn written(room: &Room, name: &str, changes: &[&[u8]]) -> Vec<u8> {
    let writer = ChangesWriter::begin(room.fd(), name, Follows::None).expect("begins");
    for change in changes {
        assert_eq!(writer.queue(change.to_vec()), Queued::Joined);
    }
    assert_eq!(writer.finish().stopped, None);
    std::fs::read(room.file(name)).expect("reads")
}

/// **What is queued is read back in order, byte for byte**, whatever bytes it
/// holds. Perturbation: `push_front` in place of `push_back` in `queue`, and
/// the changes that waited together come back out of order.
#[test]
fn what_is_queued_is_read_back_in_order_byte_for_byte() {
    let room = Room::new();
    let (writer, gate, _) = gated(&room);
    let changes: Vec<Vec<u8>> = vec![
        b"first".to_vec(),
        vec![0, 0, 0, 0],
        b"a\nline\n".to_vec(),
        (0..=255).collect(),
        vec![b'\n'],
        vec![0],
        vec![7; 200_000],
    ];
    assert_eq!(writer.queue(changes[0].clone()), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    for change in &changes[1..] {
        assert_eq!(writer.queue(change.clone()), Queued::Joined);
    }
    gate.release.send(()).expect("release");
    assert_eq!(writer.finish().stopped, None);
    let (read_back, torn) = everything(&room, NAME).expect("reads");
    assert_eq!(bytes_of(&read_back), changes);
    assert!(!torn);
    let length = std::fs::metadata(room.file(NAME)).expect("stat").len();
    assert_eq!(read_back.last().expect("one").ends_at, length);
}

/// **Queueing never waits for the drive, and `behind` counts what is not yet
/// synced**, the batch in hand included. Perturbation: lower the counters
/// when the batch is taken rather than after its sync, and the first change
/// is no longer counted. Holding the lock across the write and the sync fails
/// it too, once the gate opens by itself.
#[test]
fn queue_returns_while_the_drive_is_blocked_and_behind_counts_it() {
    let room = Room::new();
    let (writer, gate, _) = gated(&room);
    let start = Instant::now();
    assert_eq!(writer.queue(vec![1; 10]), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    let one = writer.behind();
    assert_eq!((one.bytes, one.changes), (46, 1));
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(writer.queue(vec![2; 20]), Queued::Joined);
    let two = writer.behind();
    assert_eq!((two.bytes, two.changes), (46 + 56, 2));
    assert!(two.oldest.expect("an age") >= Duration::from_millis(30));
    assert_eq!(two.stopped, None);
    assert!(!writer.drain(Instant::now() + Duration::from_millis(20)));
    assert!(start.elapsed() < SOON, "nothing waited for the drive");
    gate.release.send(()).expect("release");
    assert!(writer.drain(Instant::now() + SOON));
    let after = writer.behind();
    assert_eq!(
        (after.bytes, after.changes, after.oldest, after.stopped),
        (0, 0, None, None)
    );
}

/// **Past the bound the writer stops for the run, and the file holds a whole
/// prefix with no hole.** Perturbation: refuse the change that is too much
/// without recording the stop, and the small change after it joins.
#[test]
fn past_the_bound_the_writer_stops_and_leaves_a_clean_prefix() {
    let room = Room::new();
    let (writer, gate, _) = gated(&room);
    assert_eq!(writer.queue(b"first".to_vec()), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    let mut joined = 0;
    while writer.queue(vec![9; MAX_CHANGE_BYTES]) == Queued::Joined {
        joined += 1;
        assert!(joined < 20, "the bound holds");
        assert!(writer.behind().bytes <= WAITING_BOUND);
    }
    assert_eq!(joined, 7);
    assert_eq!(writer.queue(b"after".to_vec()), Queued::Stopped);
    let behind = writer.behind();
    let why = behind.stopped.expect("says so");
    assert!(why.contains(NAME) && why.contains("would wait"), "{why}");
    // What waited is dropped; the batch in hand is still counted.
    assert_eq!((behind.bytes, behind.changes), (36 + 5, 1));
    assert!(!writer.drain(Instant::now() + SOON));
    gate.release.send(()).expect("release");
    let last = writer.finish();
    assert_eq!((last.bytes, last.changes), (0, 0));
    assert!(last.stopped.is_some());
    let (read_back, torn) = everything(&room, NAME).expect("reads");
    assert_eq!(bytes_of(&read_back), vec![b"first".to_vec()]);
    assert!(!torn);
}

/// **A change the file cannot hold stops the writer**, the largest one it can
/// does not. Perturbation: drop the `MAX_CHANGE_BYTES` arm in `queue`, and
/// the change one byte past the bound joins.
#[test]
fn an_empty_or_oversized_change_stops_the_writer() {
    let room = Room::new();
    for (name, refused) in [
        ("empty", Vec::new()),
        ("oversized", vec![1; MAX_CHANGE_BYTES + 1]),
    ] {
        let writer = ChangesWriter::begin(room.fd(), name, Follows::None).expect("begins");
        assert_eq!(writer.queue(vec![3; MAX_CHANGE_BYTES]), Queued::Joined);
        assert!(writer.drain(Instant::now() + SOON));
        assert_eq!(writer.queue(refused), Queued::Stopped, "{name}");
        assert_eq!(writer.queue(b"after".to_vec()), Queued::Stopped);
        assert!(writer.finish().stopped.is_some());
        let (read_back, torn) = everything(&room, name).expect("reads");
        assert_eq!(bytes_of(&read_back), vec![vec![3; MAX_CHANGE_BYTES]]);
        assert!(!torn);
    }
}

/// **A failing write and a failing sync each stop the writer, with the
/// reason, and it never writes again.** Perturbation: discard the drive's
/// outcome in `write_out`, and the writer goes on as if it had landed.
#[test]
fn a_failing_write_and_a_failing_sync_stop_the_writer() {
    for failing in ["write", "sync"] {
        let room = Room::new();
        let writes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&writes);
        let broken: Hook = Box::new(|| Err(std::io::Error::other("the drive is gone")));
        let (on_write, on_sync): (Hook, Hook) = if failing == "write" {
            let on_write: Hook = Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
                Err(std::io::Error::other("the drive is gone"))
            });
            (on_write, fine())
        } else {
            let on_write: Hook = Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            });
            (on_write, broken)
        };
        let (writer, _) = scripted(&room, on_write, on_sync);
        assert_eq!(writer.queue(b"one".to_vec()), Queued::Joined);
        assert!(!writer.drain(Instant::now() + SOON), "{failing}");
        let behind = writer.behind();
        assert_eq!((behind.bytes, behind.changes), (0, 0));
        let why = behind.stopped.expect("says so");
        assert!(
            why.contains(NAME) && why.contains(&format!("{failing}: the drive is gone")),
            "{why}"
        );
        assert_eq!(writer.queue(b"two".to_vec()), Queued::Stopped);
        assert_eq!(writer.finish().stopped, Some(why));
        assert_eq!(writes.load(Ordering::SeqCst), 1);
    }
}

/// **The changes that wait go out under one sync.** Perturbation: have the
/// writer take one change at a time, and each costs a sync of its own.
#[test]
fn changes_that_wait_go_out_under_one_sync() {
    let room = Room::new();
    let (writer, gate, _) = gated(&room);
    assert_eq!(writer.queue(b"first".to_vec()), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    for n in 0..5u8 {
        assert_eq!(writer.queue(vec![n; 3]), Queued::Joined);
    }
    gate.release.send(()).expect("release");
    assert!(writer.drain(Instant::now() + SOON));
    assert_eq!(gate.syncs.load(Ordering::SeqCst), 2);
}

/// **Finishing writes what waits.** Perturbation: have `finish` close with
/// `Abandon`, and what waited behind the batch in hand is lost.
#[test]
fn finish_writes_what_waits() {
    let room = Room::new();
    let (writer, gate, gone) = gated(&room);
    assert_eq!(writer.queue(b"first".to_vec()), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    assert_eq!(writer.queue(b"second".to_vec()), Queued::Joined);
    let (done_tx, done) = channel();
    let finishing = std::thread::spawn(move || {
        let _ = done_tx.send(writer.finish());
    });
    assert!(done.recv_timeout(Duration::from_millis(200)).is_err());
    gate.release.send(()).expect("release");
    let behind = done.recv_timeout(SOON).expect("finishes");
    finishing.join().expect("joins");
    assert_eq!((behind.changes, behind.stopped), (0, None));
    assert!(gone.load(Ordering::SeqCst));
    let (read_back, _) = everything(&room, NAME).expect("reads");
    assert_eq!(
        bytes_of(&read_back),
        vec![b"first".to_vec(), b"second".to_vec()]
    );
}

/// **Dropping the writer ends its thread after the batch in hand** and leaves
/// a file that reads. Perturbation: take the join out of `close`, and the drop
/// returns while the thread still holds the file.
#[test]
fn dropping_the_writer_ends_the_thread_and_leaves_a_readable_file() {
    let room = Room::new();
    let (writer, gate, gone) = gated(&room);
    assert_eq!(writer.queue(b"first".to_vec()), Queued::Joined);
    gate.entered.recv_timeout(SOON).expect("syncing");
    assert_eq!(writer.queue(b"left waiting".to_vec()), Queued::Joined);
    let (done_tx, done) = channel();
    let dropping = std::thread::spawn(move || {
        drop(writer);
        let _ = done_tx.send(());
    });
    assert!(
        done.recv_timeout(Duration::from_millis(200)).is_err(),
        "the drop waits for the batch in hand"
    );
    gate.release.send(()).expect("release");
    done.recv_timeout(SOON).expect("the drop returns");
    dropping.join().expect("joins");
    assert!(gone.load(Ordering::SeqCst), "the file is let go");
    let (read_back, torn) = everything(&room, NAME).expect("reads");
    assert_eq!(bytes_of(&read_back), vec![b"first".to_vec()]);
    assert!(!torn);
}

/// The file as it is where the drive had confirmed it up to `at` alone.
fn confirmed_to(at: usize, whole: &[u8]) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    bytes[MARK_AT as usize..HEADER_BYTES as usize].copy_from_slice(&mark(at as u64));
    bytes
}

/// **A file cut anywhere inside its last entry reads as every entry before it,
/// and says it was torn.** Perturbation: make fewer bytes than an entry's head
/// a fault, and the shortest cuts refuse.
#[test]
fn a_cut_inside_the_last_entry_is_a_torn_end() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one", b"two", b"the last one"]);
    let (changes, _) = everything(&room, NAME).expect("reads");
    let before_last = changes[1].ends_at as usize;
    for cut in before_last..whole.len() {
        std::fs::write(room.file("cut"), &confirmed_to(before_last, &whole)[..cut]).expect("cuts");
        let (read_back, torn) = everything(&room, "cut").expect("reads");
        assert_eq!(read_back, changes[..2], "cut at {cut}");
        assert_eq!(torn, cut != before_last, "cut at {cut}");
    }
}

/// **A file cut inside its header is a fault**, never an empty file.
/// Perturbation: answer `None` from `read` for a short header.
#[test]
fn a_cut_inside_the_header_is_a_fault() {
    let room = Room::new();
    let whole = written(&room, NAME, &[]);
    assert_eq!(whole.len() as u64, HEADER_BYTES);
    for cut in 0..whole.len() {
        std::fs::write(room.file("cut"), &whole[..cut]).expect("cuts");
        let fault = read(room.fd(), "cut").expect_err("refuses");
        assert!(fault.to_string().contains("changes file cut: "), "{fault}");
    }
}

/// **A bad entry that the drive had confirmed is damage and a fault, wherever
/// it stands, and one it had not is a torn end, whatever follows it.** One bit
/// is turned in the length, so that it claims less, more, or past the file's
/// end, in the checksum and in the change. A power cut can leave zeros, or a
/// later part of a batch without an earlier one, and neither may stop a load.
/// Perturbations: judge by what the length claims, as a file with no mark
/// would, and the length past the end in the middle ends the reading quietly;
/// treat every bad entry as damage, and the unconfirmed ones stop a load.
#[test]
fn a_bad_entry_is_damage_before_the_mark_and_a_torn_end_past_it() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one", b"two", b"six"]);
    let (changes, _) = everything(&room, NAME).expect("reads");
    let starts = [changes[0].ends_at as usize, changes[1].ends_at as usize];
    for (nth, start) in starts.into_iter().enumerate() {
        for (within, bit) in [
            (0, 4),
            (0, 1),
            (2, 1),
            (3, 0x80),
            (10, 4),
            (ENTRY_HEAD_BYTES + 1, 4),
        ] {
            let mut bytes = whole.clone();
            bytes[start + within] ^= bit;
            std::fs::write(room.file("bad"), &bytes).expect("writes");
            let mut file = read(room.fd(), "bad").expect("opens").expect("stands");
            for change in &changes[..=nth] {
                assert_eq!(file.next_change(), Ok(Some(change.clone())));
            }
            let fault = file.next_change().expect_err("damage");
            assert!(fault.to_string().contains("damaged"), "{fault}");
            assert_eq!(file.next_change(), Err(fault), "a fault is never an end");

            std::fs::write(room.file("bad"), confirmed_to(start, &bytes)).expect("writes");
            let (read_back, torn) = everything(&room, "bad").expect("reads");
            assert_eq!(read_back, changes[..=nth], "entry {nth} within {within}");
            assert!(torn, "entry {nth} within {within}");
        }
    }
    let mut zeros = whole.clone();
    zeros.resize(whole.len() + 5000, 0);
    std::fs::write(room.file("bad"), &zeros).expect("writes");
    assert_eq!(everything(&room, "bad"), Ok((changes, true)));
}

/// **The mark says what the drive confirmed, and a file shorter than that is a
/// fault**: a change that was on the drive is gone, and a load says so.
/// Perturbations: write the mark before the sync, and a failed sync leaves one
/// that is not true; take out the comparison with the length, and the shorter
/// file reads as whole.
#[test]
fn the_mark_covers_what_was_synced_and_no_more() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one", b"two"]);
    let (changes, _) = everything(&room, NAME).expect("reads");
    assert_eq!(whole, confirmed_to(whole.len(), &whole));
    let cut = changes[0].ends_at as usize;
    std::fs::write(room.file("cut"), &whole[..cut]).expect("cuts");
    let fault = read(room.fd(), "cut").expect_err("refuses");
    assert!(fault.to_string().contains("shorter"), "{fault}");

    remove(room.fd(), NAME).expect("removes");
    let failing: Hook = Box::new(|| Err(std::io::Error::other("no")));
    let (writer, _) = scripted(&room, fine(), failing);
    writer.queue(b"one".to_vec());
    assert!(writer.finish().stopped.is_some());
    let bytes = std::fs::read(room.file(NAME)).expect("reads");
    assert_eq!(bytes, confirmed_to(HEADER_BYTES as usize, &bytes));
}

/// **Resume cuts at the place given, and what is added after it reads back
/// with no trace of what was cut.** Perturbation: take out the `set_len`, and
/// the end of the cut entries stays behind the new one; leave the old mark, and
/// a file cut and not added to reads as shorter than its mark.
#[test]
fn resume_cuts_at_the_place_given_and_goes_on() {
    let room = Room::new();
    written(&room, NAME, &[b"kept", &[5; 500], b"also cut"]);
    let (changes, _) = everything(&room, NAME).expect("reads");
    // Nothing is added the first time, so the mark is the cut's own.
    let writer = ChangesWriter::resume(room.fd(), NAME, changes[0].ends_at).expect("resumes");
    assert_eq!(writer.finish().stopped, None);
    assert_eq!(
        everything(&room, NAME),
        Ok((vec![changes[0].clone()], false))
    );
    let writer = ChangesWriter::resume(room.fd(), NAME, changes[0].ends_at).expect("resumes");
    assert_eq!(writer.queue(b"new".to_vec()), Queued::Joined);
    assert_eq!(writer.finish().stopped, None);
    let (read_back, torn) = everything(&room, NAME).expect("reads");
    assert_eq!(
        bytes_of(&read_back),
        vec![b"kept".to_vec(), b"new".to_vec()]
    );
    assert!(!torn);
    let length = std::fs::metadata(room.file(NAME)).expect("stat").len();
    assert_eq!(read_back[1].ends_at, length);
    let bytes = std::fs::read(room.file(NAME)).expect("reads");
    assert_eq!(bytes, confirmed_to(bytes.len(), &bytes), "marked again");
}

/// **A cut outside the entries is refused and the file is left as it was**,
/// since a cut past the end would leave a hole. Perturbation: take out the
/// range check in `resume`.
#[test]
fn resume_refuses_a_cut_inside_the_header_or_past_the_end() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one"]);
    for at in [0, HEADER_BYTES - 1, whole.len() as u64 + 1] {
        assert!(ChangesWriter::resume(room.fd(), NAME, at).is_err(), "{at}");
    }
    assert_eq!(std::fs::read(room.file(NAME)).expect("reads"), whole);
    assert!(ChangesWriter::resume(room.fd(), "absent", HEADER_BYTES).is_err());
    assert!(!room.file("absent").exists());
}

/// **Begin never writes over a file that stands.** Perturbation: drop
/// `O_EXCL` from `begin_through`.
#[test]
fn begin_refuses_a_name_that_stands() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one"]);
    assert!(ChangesWriter::begin(room.fd(), NAME, Follows::None).is_err());
    assert_eq!(std::fs::read(room.file(NAME)).expect("reads"), whole);
}

/// **No link at the name is followed**, by begin, resume or read.
/// Perturbation: drop `O_NOFOLLOW` from `open_regular`, and resume and read
/// reach the file the link names.
#[test]
fn a_link_at_the_name_is_refused() {
    let room = Room::new();
    let whole = written(&room, "target", &[b"one"]);
    std::os::unix::fs::symlink(room.file("target"), room.file(NAME)).expect("links");
    assert!(ChangesWriter::begin(room.fd(), NAME, Follows::None).is_err());
    assert!(ChangesWriter::resume(room.fd(), NAME, HEADER_BYTES).is_err());
    let fault = read(room.fd(), NAME).expect_err("refuses");
    assert!(fault.to_string().contains("symbolic link"), "{fault}");
    assert_eq!(std::fs::read(room.file("target")).expect("reads"), whole);
}

/// **Only a regular file in the room is read**: not a pipe, not a directory,
/// not a path that leaves the room. Perturbation: take out the file type
/// check, and the reason no longer says what stands there.
#[test]
fn only_a_regular_file_in_the_room_is_read() {
    let room = Room::new();
    nix::unistd::mkfifo(&room.file("pipe"), Mode::S_IRUSR | Mode::S_IWUSR).expect("fifo");
    std::fs::create_dir(room.file("dir")).expect("dir");
    for name in ["pipe", "dir"] {
        let fault = read(room.fd(), name).expect_err("refuses");
        assert!(fault.to_string().contains("not a regular file"), "{fault}");
    }
    for name in ["", "..", "dir/../pipe"] {
        let fault = read(room.fd(), name).expect_err("refuses");
        assert!(fault.to_string().contains("not a name"), "{fault}");
    }
}

/// **What the file follows survives the round trip**, in both forms.
/// Perturbation: write a flag of 0 for both forms in `header`.
#[test]
fn follows_survives_the_round_trip() {
    let room = Room::new();
    for (name, follows) in [
        ("none", Follows::None),
        ("zeros", Follows::SavePoint([0; 32])),
        ("some", Follows::SavePoint([0xab; 32])),
    ] {
        ChangesWriter::begin(room.fd(), name, follows).expect("begins");
        let file = read(room.fd(), name).expect("reads").expect("stands");
        assert_eq!(file.follows, follows, "{name}");
    }
}

/// **A wrong magic, version or header checksum is a fault.** Perturbation:
/// take out the header's checksum comparison, and a changed digest is read as
/// another save point's.
#[test]
fn a_wrong_header_is_a_fault() {
    let room = Room::new();
    let whole = written(&room, NAME, &[b"one"]);
    for (at, why) in [
        (0, "not a changes file"),
        (7, "version"),
        (8, "header fails its check"),
        (20, "header fails its check"),
        (50, "header fails its check"),
        (75, "mark"),
        (100, "mark"),
    ] {
        let mut bytes = whole.clone();
        bytes[at] ^= 2;
        std::fs::write(room.file("bad"), &bytes).expect("writes");
        let fault = read(room.fd(), "bad").expect_err("refuses");
        assert!(fault.to_string().contains(why), "{at}: {fault}");
    }
}

/// **A removed file is gone, and an absent one is no fault and reads as
/// none.** Each removal syncs the room, the second too, since the first's sync
/// may have failed. Perturbations: make `ENOENT` a fault in `remove`; answer an
/// absent name with no sync.
#[test]
fn remove_takes_the_file_and_accepts_its_absence() {
    let room = Room::new();
    written(&room, NAME, &[b"one"]);
    let before = SYNCS.get().0;
    assert_eq!(remove(room.fd(), NAME), Ok(()));
    assert!(!room.file(NAME).exists());
    assert_eq!(remove(room.fd(), NAME), Ok(()));
    assert_eq!(SYNCS.get().0 - before, 2);
    assert!(read(room.fd(), NAME).expect("no fault").is_none());
}
