use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::*;
use crate::scratch::Folder;

const AMPLE: u64 = 1 << 30;

// ------------------------------------------------------------ the kill

/// The child of the kill test ends itself at the step it is told.
const KILL_AT: &str = "WEAVER_STORE_TEST_KILL_AT";

pub(super) fn step() {
    static STEPS: AtomicU32 = AtomicU32::new(0);
    let Ok(at) = std::env::var(KILL_AT) else {
        return;
    };
    if STEPS.fetch_add(1, Ordering::Relaxed) + 1 == at.parse::<u32>().unwrap() {
        nix::sys::signal::raise(nix::sys::signal::Signal::SIGKILL).unwrap();
    }
}

// ------------------------------------------------------------ the places

fn far() -> Instant {
    Instant::now() + Duration::from_secs(120)
}

/// A store whose drive judgment is off, so that no test turns on how full this
/// machine's drive is.
fn opened(at: &Folder, limit: u64) -> Store {
    Store::open_with(&at.fd(), limit, 0).unwrap()
}

fn put(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn mode_of(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

fn set_time(path: &Path, time: i128) {
    utimensat(
        nix::fcntl::AT_FDCWD,
        path,
        &TimeSpec::UTIME_OMIT,
        &timespec(time),
        UtimensatFlags::NoFollowSymlink,
    )
    .unwrap();
}

fn listed(store: &Store, sha: Sha) -> Vec<Entry> {
    store.read_list(sha).unwrap()
}

fn content_of(entries: &[Entry], path: &[u8]) -> Sha {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::File { path: at, sha, .. } if at == path => Some(*sha),
            _ => None,
        })
        .unwrap()
}

/// Every name in the store with its size and inode, to see what stayed.
fn held_names(at: &Folder) -> BTreeMap<String, (u64, u64)> {
    let mut held = BTreeMap::new();
    for folder in ["files", "lists"] {
        for entry in fs::read_dir(at.0.join(folder)).unwrap() {
            let entry = entry.unwrap();
            let meta = entry.metadata().unwrap();
            held.insert(
                format!("{folder}/{}", entry.file_name().to_string_lossy()),
                (meta.len(), meta.ino()),
            );
        }
    }
    held
}

fn assert_count(store: &Store, at: &Folder) {
    let sum: u64 = held_names(at).values().map(|(size, _)| size).sum();
    assert_eq!(store.facts(0).store, sum);
    assert_eq!(opened(at, AMPLE).facts(0).store, sum);
}

/// Flip one byte of a file in place.
fn flip(path: &Path, at: usize) {
    let mut bytes = fs::read(path).unwrap();
    bytes[at] ^= 1;
    fs::write(path, bytes).unwrap();
}

// ------------------------------------------------------------ there and back

/// A made-up folder of odd names, modes, times and kinds, from a fixed seed.
fn odd_folder(root: &Path) {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let names: [&[u8]; 7] = [
        b"new\nline",
        b"a\ttab",
        b"per%cent",
        b"spa ce",
        b"\xff\xfe no text",
        &[b'n'; 255],
        b"plain",
    ];
    let mut folders = vec![root.to_path_buf()];
    for n in 0..12 {
        let parent = folders[next() as usize % folders.len()].clone();
        let folder = parent.join(format!("d{n}"));
        fs::create_dir(&folder).unwrap();
        folders.push(folder);
    }
    for n in 0..60 {
        let folder = &folders[next() as usize % folders.len()];
        let mut name = names[n % names.len()].to_vec();
        // The number goes at the end, and the long name keeps its 255.
        name.truncate(253);
        name.extend_from_slice(format!("{n:02}").as_bytes());
        let path = folder.join(OsString::from_vec(name));
        let length = next() as usize % 9000;
        let bytes: Vec<u8> = (0..length).map(|_| next() as u8).collect();
        fs::write(&path, bytes).unwrap();
        chmod(&path, [0o644, 0o600, 0o755, 0o000, 0o555][n % 5]);
        // Before 1970 for one in three, and with nanoseconds.
        let time = i128::from(next() % 4_000_000_000) * 1_000_000_007 % (1 << 62);
        set_time(&path, if n % 3 == 0 { -time } else { time });
    }
    put(root, "empty", b"");
    let holes = File::create(root.join("holes")).unwrap();
    holes.write_all_at(b"middle", 100_000).unwrap();
    holes.write_all_at(b"x", 4095).unwrap();
    holes.set_len(1 << 20).unwrap();
    symlink("nowhere at all", root.join("dangling")).unwrap();
    symlink(
        OsString::from_vec(b"%\n\xff".to_vec()),
        root.join("odd link"),
    )
    .unwrap();
    set_time(&root.join("dangling"), -1_000_000_001);
    put(root, "one name", b"two names");
    fs::hard_link(root.join("one name"), root.join("other name")).unwrap();
    nix::unistd::mkfifo(&root.join("fifo"), Mode::S_IRWXU).unwrap();
    std::os::unix::net::UnixListener::bind(root.join("socket")).unwrap();
    for (name, mode) in [
        ("shut", 0o000),
        ("read-only", 0o555),
        ("no-search", 0o600),
        ("no-read", 0o300),
    ] {
        let folder = root.join(name);
        fs::create_dir(&folder).unwrap();
        fs::create_dir(folder.join("inner")).unwrap();
        put(&folder.join("inner"), "deep", name.as_bytes());
        put(&folder, "file", name.as_bytes());
        set_time(&folder, -3);
        chmod(&folder.join("inner"), mode);
        chmod(&folder, mode);
    }
    for folder in folders.iter().skip(1).rev() {
        set_time(folder, i128::from(next() % 2_000_000_000) * 999_999_999);
    }
}

type Seen = BTreeMap<PathBuf, (u32, i64, i64, Vec<u8>)>;

/// What stands beneath a folder, read with none of the store's code: each
/// name's mode, time, and bytes or target. A shut folder or file is opened up
/// for the read and shut again. A FIFO and a socket are left out.
fn seen(root: &Path, folder: &Path, out: &mut Seen) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let meta = fs::symlink_metadata(&path).unwrap();
        let mode = meta.mode() & 0o7777;
        let bytes = if meta.is_symlink() {
            fs::read_link(&path).unwrap().into_os_string().into_vec()
        } else if meta.is_dir() {
            chmod(&path, 0o700);
            seen(root, &path, out);
            chmod(&path, mode);
            Vec::new()
        } else if meta.is_file() {
            chmod(&path, 0o600);
            let bytes = fs::read(&path).unwrap();
            chmod(&path, mode);
            bytes
        } else {
            continue;
        };
        let name = path.strip_prefix(root).unwrap().to_path_buf();
        out.insert(name, (mode, meta.mtime(), meta.mtime_nsec(), bytes));
    }
}

/// Perturbations seen to fail: no owner's bits for a shut folder or file; the
/// folders' times set as they are made; a link's time not set.
#[test]
fn a_folder_saved_and_laid_is_the_same_folder() {
    let (from, to, again) = (Folder::new("from"), Folder::new("to"), Folder::new("again"));
    let (one, two) = (Folder::new("store"), Folder::new("store2"));
    odd_folder(&from.0);
    let mut before = Seen::new();
    seen(&from.0, &from.0, &mut before);
    let mut store = opened(&one, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    assert_eq!(saved.skipped, 2);
    // The program's modes are its own again.
    for (name, mode) in [("shut", 0), ("no-search", 0o600), ("no-read", 0o300)] {
        assert_eq!(mode_of(&from.0.join(name)), mode, "{name}");
    }

    let laid = store.lay(&to.fd(), saved.list, far()).unwrap();
    assert_eq!((laid.files, laid.bytes), (saved.files, saved.bytes));
    assert_eq!(mode_of(&to.0.join("shut")), 0);
    let mut other = opened(&two, AMPLE);
    let second = other.save(&to.fd(), far()).unwrap();
    assert_eq!(second.skipped, 0);
    assert_eq!(second.list, saved.list);
    assert_eq!(
        fs::read(one.0.join("lists").join(saved.list.to_string())).unwrap(),
        fs::read(two.0.join("lists").join(second.list.to_string())).unwrap()
    );
    // The two lists could agree and both be wrong, so the folders are read too.
    let mut after = Seen::new();
    seen(&to.0, &to.0, &mut after);
    assert_eq!(before.len(), after.len());
    for (name, was) in &before {
        assert!(after.get(name) == Some(was), "{name:?}");
    }
    let lays_again = other.lay(&again.fd(), second.list, far()).unwrap();
    assert_eq!(lays_again, laid);
}

/// Perturbation: write every block, and both files take their whole size.
#[test]
fn holes_are_left_in_the_copy_and_in_the_folder() {
    let (from, to, at) = (Folder::new("from"), Folder::new("to"), Folder::new("store"));
    let file = File::create(from.0.join("sparse")).unwrap();
    file.write_all_at(b"end", 8 << 20).unwrap();
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    let sha = content_of(&listed(&store, saved.list), b"sparse");
    let copy = fs::metadata(at.0.join("files").join(sha.to_string())).unwrap();
    assert_eq!(copy.len(), (8 << 20) + 3);
    assert!(copy.blocks() * 512 < 1 << 20, "{} blocks", copy.blocks());
    store.lay(&to.fd(), saved.list, far()).unwrap();
    let laid = fs::metadata(to.0.join("sparse")).unwrap();
    assert_eq!(laid.len(), (8 << 20) + 3);
    assert!(laid.blocks() * 512 < 1 << 20, "{} blocks", laid.blocks());
}

#[test]
fn a_shut_folder_itself_is_read_and_shut_again() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", b"a");
    let fd = from.fd();
    chmod(&from.0, 0);
    let saved = opened(&at, AMPLE).save(&fd, far());
    let mode = mode_of(&from.0);
    chmod(&from.0, 0o700);
    assert_eq!(saved.unwrap().files, 1);
    assert_eq!(mode, 0);
}

/// Perturbation: take a held content by its size and time, and the second list
/// names the first content.
#[test]
fn a_change_that_keeps_size_and_time_is_saved() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    let path = put(&from.0, "a", b"first");
    set_time(&path, 7);
    let mut store = opened(&at, AMPLE);
    let first = store.save(&from.fd(), far()).unwrap();
    fs::write(&path, b"other").unwrap();
    set_time(&path, 7);
    let second = store.save(&from.fd(), far()).unwrap();
    assert_ne!(first.list, second.list);
    assert_eq!(
        content_of(&listed(&store, second.list), b"a"),
        Sha::of(b"other")
    );
    assert_count(&store, &at);
}

/// Perturbations: copy each file whatever the store holds, and a full store
/// refuses an unchanged folder; write a list that is there again, and its
/// inode changes.
#[test]
fn what_the_store_holds_is_not_written_again() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    // Two contents of one size, and one content under two names.
    put(&from.0, "a", &[1; 5000]);
    put(&from.0, "b", &[2; 5000]);
    put(&from.0, "c", &[1; 5000]);
    let mut store = opened(&at, AMPLE);
    let first = store.save(&from.fd(), far()).unwrap();
    let held = held_names(&at);
    assert_eq!(held.len(), 3, "two contents and a list");
    store.limit = store.held;
    let second = store.save(&from.fd(), far()).unwrap();
    assert_eq!(first, second);
    assert_eq!(held_names(&at), held);
    let mut again = opened(&at, store.held);
    assert_eq!(again.save(&from.fd(), far()).unwrap(), first);
    assert_eq!(held_names(&at), held);
}

/// Perturbation: take a content by its name alone, and the cut one stays.
#[test]
fn a_held_content_of_another_size_is_written_again() {
    let (from, to, at) = (Folder::new("from"), Folder::new("to"), Folder::new("store"));
    put(&from.0, "a", b"whole content");
    // Another of the same size, so that the size is one the store holds and the
    // name is looked up.
    put(&from.0, "b", b"other content");
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    let held =
        at.0.join("files")
            .join(Sha::of(b"whole content").to_string());
    fs::write(&held, b"cut").unwrap();
    let mut store = opened(&at, AMPLE);
    assert_eq!(store.save(&from.fd(), far()).unwrap().list, saved.list);
    assert_eq!(fs::read(&held).unwrap(), b"whole content");
    assert_count(&store, &at);
    store.lay(&to.fd(), saved.list, far()).unwrap();
}

/// 2,000 folders one inside another, made and left by descriptors, since their
/// whole path may be longer than a call takes.
fn deep(root: &Folder, name: &str) {
    let mut here = root.fd();
    for _ in 0..2000 {
        mkdirat(&here, name, Mode::S_IRWXU).unwrap();
        here = openat(&here, name, OFlag::O_PATH, Mode::empty()).unwrap();
    }
}

/// Perturbation: drop the length's judgment, and the longer one fails with
/// the system's `ENAMETOOLONG` and no path.
#[test]
fn deep_folders_go_by_the_paths_length() {
    let (short, long) = (Folder::new("short"), Folder::new("long"));
    let (to, at) = (Folder::new("to"), Folder::new("store"));
    deep(&short, "d");
    deep(&long, "dd");
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&short.fd(), far()).unwrap();
    store.lay(&to.fd(), saved.list, far()).unwrap();
    assert_eq!(listed(&store, saved.list).len(), 2000);
    let failure = store.save(&long.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFailed);
    assert_eq!(
        failure.detail,
        format!("a path is too long: {}", &"dd/".repeat(27)[..80])
    );
}

// ------------------------------------------------------------ a failed save

/// Perturbations: leave the copies or the renamed contents after a failure,
/// and the store holds more than it held; drop the walk's `Restore`, and the
/// shut folder stays open.
#[test]
fn a_failed_save_leaves_the_store_and_the_modes_as_they_were() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", &[1; 4000]);
    let mut store = opened(&at, AMPLE);
    store.save(&from.fd(), far()).unwrap();
    let held = held_names(&at);
    let count = store.held;
    let shut = from.0.join("shut");
    fs::create_dir(&shut).unwrap();
    put(&shut, "b", &[2; 5000]);
    put(&shut, "c", &[3; 6000]);
    chmod(&shut, 0);

    // No room for the second new content, then none for the list, after both
    // contents have their names.
    for more in [8000, 11_100] {
        store.limit = count + more;
        let failure = store.save(&from.fd(), far()).unwrap_err();
        assert_eq!(failure.word, Word::StoreFull, "{failure:?}");
        assert_eq!(held_names(&at), held, "{more}");
        assert_eq!(store.held, count);
        assert_eq!(mode_of(&shut), 0);
    }
    store.limit = AMPLE;

    store.drive_left = u64::MAX;
    let failure = store.save(&from.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFull);
    assert_eq!(held_names(&at), held);
    store.drive_left = 0;

    store.list_most = 100;
    let failure = store.save(&from.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFull);
    assert!(failure.detail.contains("too many names"), "{failure:?}");
    assert_eq!(held_names(&at), held);
    store.list_most = LIST_MOST;

    let failure = store.save(&from.fd(), Instant::now()).unwrap_err();
    assert_eq!(failure.word, Word::TimeOut);
    assert_eq!(held_names(&at), held);
    assert_eq!(mode_of(&shut), 0);
    store.save(&from.fd(), far()).unwrap();
    assert_count(&store, &at);
}

/// **A save that fails between its copies and their names leaves none of
/// them**, the one it was about to name among them. A folder of a content's
/// name refuses the rename. Perturbation: take the copy off the list before
/// its rename, and its file stays.
#[test]
fn a_save_that_fails_at_a_name_leaves_no_copy() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", &[1; 5000]);
    put(&from.0, "b", &[2; 6000]);
    let mut store = opened(&at, AMPLE);
    let least = [Sha::of(&[1; 5000]), Sha::of(&[2; 6000])].into_iter().min();
    let taken = at.0.join("files").join(least.unwrap().to_string());
    fs::create_dir(&taken).unwrap();
    let failure = store.save(&from.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFailed, "{failure:?}");
    let left: Vec<_> = fs::read_dir(at.0.join("files"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left, [taken]);
    assert_eq!(store.held, 0);
}

/// A failed save takes back what is new and leaves a content it wrote in the
/// place of a cut one, since an earlier list names it. Perturbation: take that
/// one back too, and the earlier list has no content.
#[test]
fn a_failed_save_leaves_a_content_it_mended() {
    let (from, to, at) = (Folder::new("from"), Folder::new("to"), Folder::new("store"));
    put(&from.0, "a", &[1; 5000]);
    put(&from.0, "b", &[2; 5000]);
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    let content = |bytes: &[u8]| at.0.join("files").join(Sha::of(bytes).to_string());
    fs::write(content(&[1; 5000]), b"cut").unwrap();
    put(&from.0, "c", &[3; 6000]);

    // Room for both contents, and none for the list after them.
    let mut store = opened(&at, AMPLE);
    store.limit = store.held + 11_000;
    let failure = store.save(&from.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFull, "{failure:?}");
    assert_eq!(fs::read(content(&[1; 5000])).unwrap(), [1; 5000]);
    assert!(!content(&[3; 6000]).exists());
    assert_count(&store, &at);
    store.lay(&to.fd(), saved.list, far()).unwrap();
}

/// The clock is read between the blocks of one file, so a file far larger than
/// the time allows ends the save while it is being read. Perturbation: drop
/// the clock's read from `pieces`, and the save reads all of it first.
#[test]
fn the_time_ends_a_save_within_a_file() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    let file = File::create(from.0.join("large")).unwrap();
    file.set_len(4 << 30).unwrap();
    let mut store = opened(&at, u64::MAX);
    let began = Instant::now();
    let failure = store
        .save(&from.fd(), began + Duration::from_millis(100))
        .unwrap_err();
    assert_eq!(failure.word, Word::TimeOut);
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "{:?}",
        began.elapsed()
    );
    assert!(held_names(&at).is_empty());
}

/// A list that is there is not written again, so what its contents lack is
/// counted as they are copied. Perturbation: leave the pending copies out of
/// the count, and each content alone is under the limit.
#[test]
fn the_copies_of_one_save_are_counted_together() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", &[1; 5000]);
    put(&from.0, "b", &[2; 6000]);
    let mut store = opened(&at, AMPLE);
    store.save(&from.fd(), far()).unwrap();
    for bytes in [[1; 5000].as_slice(), &[2; 6000]] {
        fs::remove_file(at.0.join("files").join(Sha::of(bytes).to_string())).unwrap();
    }
    let mut store = opened(&at, AMPLE);
    store.limit = store.held + 10_999;
    let failure = store.save(&from.fd(), far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFull);
    store.limit += 1;
    store.save(&from.fd(), far()).unwrap();
    assert_count(&store, &at);
}

#[test]
fn the_words_of_a_full_drive_and_the_detail_are_bounded() {
    assert_eq!(store("x")(Errno::ENOSPC).word, Word::StoreFull);
    assert_eq!(store("x")(Errno::EIO).word, Word::StoreFailed);
    assert_eq!(folder_fault(b"a")(Errno::ENOSPC).word, Word::FolderFull);
    assert_eq!(folder_fault(b"a")(Errno::EDQUOT).word, Word::FolderFull);
    assert_eq!(folder_fault(b"a\nb")(Errno::EIO).word, Word::StoreFailed);
    assert_eq!(
        folder_fault(b"a")(Errno::ENAMETOOLONG).word,
        Word::ListDamaged
    );
    let failure = Failure::new(Word::StoreFailed, format!("\n\u{e9}{}", "x".repeat(400)));
    assert_eq!(failure.detail.len(), 300);
    assert!(failure.detail.starts_with("%0A%C3%A9xx"));
}

// ------------------------------------------------------------ the lay

/// Perturbations: drop the SHA's check of the list, or of a content, and the
/// flipped one is laid.
#[test]
fn a_damaged_store_refuses_the_lay() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a\nb", b"content");
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    let list = at.0.join("lists").join(saved.list.to_string());
    let content = at.0.join("files").join(Sha::of(b"content").to_string());
    let refused = |store: &mut Store, sha| {
        let to = Folder::new("to");
        store.lay(&to.fd(), sha, far()).unwrap_err()
    };

    let missing = refused(&mut store, Sha::of(b"no list"));
    assert_eq!(missing.word, Word::ListMissing);

    let good = fs::read(&list).unwrap();
    // A byte of the time: the text still parses.
    let time = good.len() - "\ta%0Ab\n".len() - 1;
    flip(&list, time);
    assert!(list::parse(&fs::read(&list).unwrap()).is_ok());
    assert_eq!(refused(&mut store, saved.list).word, Word::ListDamaged);
    fs::write(&list, &good).unwrap();

    flip(&content, 3);
    let failure = refused(&mut store, saved.list);
    assert_eq!(failure.word, Word::ListDamaged);
    assert!(failure.detail.ends_with(": a%0Ab"), "{failure:?}");

    for damaged in [&b"cont"[..], b"content and more"] {
        fs::write(&content, damaged).unwrap();
        assert_eq!(refused(&mut store, saved.list).word, Word::ListDamaged);
    }
    fs::remove_file(&content).unwrap();
    assert_eq!(refused(&mut store, saved.list).word, Word::ListDamaged);

    // A list with its own SHA that no `write` wrote.
    let other = b"# weaver files 1\nfolder\t-\t0755\t-\t0\t..\n";
    fs::write(at.0.join("lists").join(Sha::of(other).to_string()), other).unwrap();
    assert_eq!(refused(&mut store, Sha::of(other)).word, Word::ListDamaged);
}

#[test]
fn a_lay_writes_over_nothing_and_keeps_to_its_time() {
    let (from, to, at) = (Folder::new("from"), Folder::new("to"), Folder::new("store"));
    put(&from.0, "a", b"saved");
    let mut store = opened(&at, AMPLE);
    let saved = store.save(&from.fd(), far()).unwrap();
    // A list of a link alone, so that neither a content's read nor the
    // folders' pass looks at the clock.
    let bare = Folder::new("bare");
    symlink("nowhere", bare.0.join("l")).unwrap();
    let links = store.save(&bare.fd(), far()).unwrap();
    let late = store.lay(&to.fd(), links.list, Instant::now()).unwrap_err();
    assert_eq!(late.word, Word::TimeOut);
    put(&to.0, "a", b"there");
    let failure = store.lay(&to.fd(), saved.list, far()).unwrap_err();
    assert_eq!(failure.word, Word::StoreFailed);
    assert_eq!(fs::read(to.0.join("a")).unwrap(), b"there");
}

// ------------------------------------------------------------ the store

/// Perturbation: keep the foreign names at `open`, and they stay counted.
#[test]
fn open_makes_its_folders_removes_a_cut_saves_copies_and_counts() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", b"abc");
    let saved = opened(&at, AMPLE).save(&from.fd(), far()).unwrap();
    for folder in ["files", "lists"] {
        assert_eq!(mode_of(&at.0.join(folder)), 0o700);
        put(&at.0.join(folder), ".new-9", b"cut");
    }
    let list = at.0.join("lists").join(saved.list.to_string());
    assert_eq!(mode_of(&list), 0o600);
    let content = at.0.join("files").join(Sha::of(b"abc").to_string());
    assert_eq!(mode_of(&content), 0o600);
    let store = opened(&at, AMPLE);
    assert_eq!(held_names(&at).len(), 2);
    let size = 3 + fs::metadata(list).unwrap().len();
    assert_eq!(store.facts(0).store, size);
}

/// Perturbations: take `room` without the drive's part, or without
/// `saturating_sub`.
#[test]
fn the_facts_are_the_five() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    put(&from.0, "a", b"abc");
    let mut store = opened(&at, AMPLE);
    assert_eq!(store.facts(5).list, None);
    let saved = store.save(&from.fd(), far()).unwrap();
    let held = store.held;
    assert_eq!(
        store.facts(3),
        Facts {
            list: Some(saved.list),
            folder: 3,
            store: held,
            limit: AMPLE,
            room: AMPLE - held,
        }
    );
    store.limit = 1;
    assert_eq!(store.facts(3).room, 0);
    store.limit = u64::MAX;
    store.drive_left = u64::MAX;
    assert_eq!(store.facts(3).room, 0);
    assert_eq!(Store::open(&at.fd(), 1).unwrap().drive_left, 2 << 30);
}

/// Perturbations: forget `used`, and this run's list goes; remove a content
/// without asking `named`; count no removal, and the count parts from a fresh
/// `open`'s.
#[test]
fn tidy_keeps_the_named_lists_and_this_runs_and_the_count_holds() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    let mut store = opened(&at, AMPLE);
    let mut lists = Vec::new();
    put(&from.0, "stays", b"stays");
    for round in 0..6 {
        put(&from.0, "changes", format!("round {round}").as_bytes());
        lists.push(store.save(&from.fd(), far()).unwrap().list);
        assert_count(&store, &at);
    }
    // All of this run's stay, whatever is asked.
    store.tidy(&BTreeSet::new(), false, far()).unwrap();
    assert_eq!(held_names(&at).len(), 13);

    let mut store = opened(&at, AMPLE);
    let to = Folder::new("to");
    store.lay(&to.fd(), lists[4], far()).unwrap();
    let keep = BTreeSet::from([lists[1], Sha::of(b"not there")]);
    store.tidy(&keep, false, far()).unwrap();
    assert_eq!(held_names(&at).len(), 5, "two lists and three contents");
    assert_count(&store, &at);
    for list in [lists[1], lists[4]] {
        let to = Folder::new("to");
        store.lay(&to.fd(), list, far()).unwrap();
    }
    // A content that was removed is written again.
    put(&from.0, "changes", b"round 0");
    assert_eq!(store.save(&from.fd(), far()).unwrap().list, {
        let entries = listed(&store, store.last.unwrap());
        Sha::of(list::write(&entries).as_bytes())
    });
    assert_count(&store, &at);
}

/// **Where no list goes, the lists are not read**, so a load of an agent with
/// many save points waits for none of them, and what a cut save left goes when
/// it is asked for. Past its time a tidying removes nothing.
///
/// Perturbations: drop the early return, and the leftover goes at the first;
/// drop the clock, and the second list goes.
#[test]
fn tidy_reads_nothing_where_no_list_goes_and_stops_at_its_time() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    let mut store = opened(&at, AMPLE);
    put(&from.0, "a", b"one");
    let first = store.save(&from.fd(), far()).unwrap().list;
    let left = Sha::of(b"left").to_string();
    std::fs::write(at.0.join("files").join(&left), b"left").unwrap();
    let keep = BTreeSet::from([first]);
    store.tidy(&keep, false, far()).unwrap();
    assert!(at.0.join("files").join(&left).exists());
    store.tidy(&keep, true, far()).unwrap();
    assert!(!at.0.join("files").join(&left).exists());

    put(&from.0, "a", b"two");
    let second = store.save(&from.fd(), far()).unwrap().list;
    let mut store = opened(&at, AMPLE);
    let why = store.tidy(&keep, false, Instant::now()).unwrap_err();
    assert!(why.contains("its time is over"), "{why}");
    // No list that stays, so nothing is read before the removal.
    let why = store
        .tidy(&BTreeSet::new(), false, Instant::now())
        .unwrap_err();
    assert!(why.contains("its time is over"), "{why}");
    assert_eq!(fs::read_dir(at.0.join("lists")).unwrap().count(), 2);
    let second = at.0.join("lists").join(second.to_string());
    assert!(second.exists());
    store.tidy(&keep, false, far()).unwrap();
    assert!(!second.exists());
}

/// Perturbation: pass over a list that does not read, and its neighbour's
/// removal goes ahead.
#[test]
fn tidy_removes_nothing_beside_a_damaged_list() {
    let (from, at) = (Folder::new("from"), Folder::new("store"));
    let mut store = opened(&at, AMPLE);
    put(&from.0, "a", b"one");
    let first = store.save(&from.fd(), far()).unwrap().list;
    put(&from.0, "a", b"two");
    store.save(&from.fd(), far()).unwrap();
    let mut store = opened(&at, AMPLE);
    flip(&at.0.join("lists").join(first.to_string()), 3);
    let held = held_names(&at);
    let why = store
        .tidy(&BTreeSet::from([first]), false, far())
        .unwrap_err();
    assert!(why.contains("removed nothing"), "{why}");
    assert_eq!(held_names(&at), held);
    // Not kept, the damaged one goes like any other.
    store.tidy(&BTreeSet::new(), false, far()).unwrap();
    assert!(held_names(&at).is_empty());
}

// ------------------------------------------------------------ a killed save

const CHILD_FOLDER: &str = "WEAVER_STORE_TEST_FOLDER";
const CHILD_STORE: &str = "WEAVER_STORE_TEST_STORE";

/// The kill test's child: nothing, unless the parent's variables are set.
#[test]
fn killed_child() {
    let (Some(from), Some(at)) = (
        std::env::var_os(CHILD_FOLDER),
        std::env::var_os(CHILD_STORE),
    ) else {
        return;
    };
    let folder = |path| {
        openat(
            nix::fcntl::AT_FDCWD,
            Path::new(path),
            OFlag::O_PATH | OFlag::O_DIRECTORY,
            Mode::empty(),
        )
        .unwrap()
    };
    let mut store = Store::open_with(&folder(&at), AMPLE, 0).unwrap();
    store.save(&folder(&from), far()).unwrap();
}

/// Perturbations: write the list before the contents have their names, and a
/// step leaves a list that names a content that is not there; keep the foreign
/// names at `open`, and the next save meets one.
#[test]
fn a_save_killed_at_any_step_leaves_the_earlier_list_whole() {
    use std::os::unix::process::ExitStatusExt;
    let mut steps = 0;
    loop {
        let (from, at) = (Folder::new("from"), Folder::new("store"));
        put(&from.0, "old", b"old content");
        set_time(&from.0.join("old"), 1);
        let earlier = opened(&at, AMPLE).save(&from.fd(), far()).unwrap();
        for (name, size) in [("one", 100), ("two", 200), ("three", 300)] {
            put(&from.0, name, &vec![7; size]);
            set_time(&from.0.join(name), 1);
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "store::tests::killed_child", "--test-threads=1"])
            .env(KILL_AT, (steps + 1).to_string())
            .env(CHILD_FOLDER, &from.0)
            .env(CHILD_STORE, &at.0)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        if status.success() {
            break;
        }
        assert_eq!(status.signal(), Some(libc::SIGKILL), "step {}", steps + 1);
        steps += 1;

        let mut store = opened(&at, AMPLE);
        // No list in the store names a content that is not there.
        for name in held_names(&at).keys() {
            if let Some(list) = name.strip_prefix("lists/") {
                let to = Folder::new("to");
                let list = Sha::parse(list.as_bytes()).unwrap();
                store.lay(&to.fd(), list, far()).unwrap();
            }
        }
        let to = Folder::new("to");
        let laid = store.lay(&to.fd(), earlier.list, far()).unwrap();
        assert_eq!((laid.files, laid.bytes), (1, 11), "step {steps}");
        let saved = store.save(&from.fd(), far()).unwrap();
        assert_eq!(saved.files, 4, "step {steps}");
        let to = Folder::new("to");
        store.lay(&to.fd(), saved.list, far()).unwrap();
        assert!(
            held_names(&at)
                .keys()
                .all(|name| Sha::parse(&name.as_bytes()[6..]).is_some()),
            "step {steps}: {:?}",
            held_names(&at)
        );
        assert_count(&store, &at);
    }
    // Three copies, the walk's end, the sync of the drive, three names, the
    // sync of `files/`, the list written, synced and named, and `lists/`.
    assert!(steps >= 13, "{steps} steps");
}
