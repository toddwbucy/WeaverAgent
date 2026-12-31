use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use super::*;
use crate::scratch::Folder;
use crate::store::Store;

fn far() -> Clocks {
    let at = Instant::now() + Duration::from_secs(60);
    Clocks { read: at, walk: at }
}

fn compare(picture: &mut Picture, at: &Folder) -> Changes {
    picture.compare(&at.fd(), far(), &mut || {})
}

/// The picture of what stands now.
fn taken(at: &Folder) -> Picture {
    let mut picture = Picture::default();
    compare(&mut picture, at);
    picture
}

/// Each change as `what kind path`.
fn said(changes: &Changes) -> Vec<String> {
    changes
        .list
        .iter()
        .map(|change| {
            format!(
                "{} {} {}",
                change.what.word(),
                change.kind.word(),
                String::from_utf8_lossy(&change.path)
            )
        })
        .collect()
}

fn write(at: &Folder, path: &str, bytes: &[u8]) {
    std::fs::write(at.0.join(path), bytes).unwrap();
}

fn mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Put a file's time of last change back to `to`.
fn set_time(path: &Path, to: std::time::SystemTime) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(to))
        .unwrap();
}

/// A file changed through a memory map, its size the same and its time set
/// back, is listed. Perturbation: keep a file's old SHA where its size and
/// time are unchanged, and nothing is listed.
#[test]
fn a_change_through_a_map_with_its_time_set_back_is_listed() {
    let at = Folder::new("picture-map");
    write(&at, "f", b"before");
    let mut picture = taken(&at);
    let path = at.0.join("f");
    let time = std::fs::metadata(&path).unwrap().modified().unwrap();
    {
        let file = std::fs::File::options()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        // SAFETY: a shared map of the six bytes of an open file, written and
        // unmapped within them.
        unsafe {
            let map = nix::libc::mmap(
                std::ptr::null_mut(),
                6,
                nix::libc::PROT_READ | nix::libc::PROT_WRITE,
                nix::libc::MAP_SHARED,
                std::os::fd::AsRawFd::as_raw_fd(&file),
                0,
            );
            assert_ne!(map, nix::libc::MAP_FAILED);
            std::ptr::copy_nonoverlapping(b"after!".as_ptr(), map.cast(), 6);
            assert_eq!(nix::libc::munmap(map, 6), 0);
        }
    }
    set_time(&path, time);
    let changes = compare(&mut picture, &at);
    assert_eq!(said(&changes), ["changed file f"]);
    assert_eq!(changes.list[0].before, Some(Sha::of(b"before")));
    assert_eq!(changes.list[0].after, Some(Sha::of(b"after!")));
    assert_eq!(changes.list[0].bytes, Some(6));
}

/// A mode alone is a change whose `before` equals its `after`, a new time
/// alone and the same bytes written again are none, and a rename is one
/// removed and one made. Perturbations: leave the mode out of what is
/// compared; compare the time too.
#[test]
fn a_mode_a_time_the_same_bytes_and_a_rename() {
    let at = Folder::new("picture-mode");
    write(&at, "a", b"one");
    write(&at, "b", b"two");
    write(&at, "c", b"three");
    let mut picture = taken(&at);
    mode(&at.0.join("a"), 0o600);
    set_time(&at.0.join("b"), std::time::UNIX_EPOCH);
    write(&at, "b", b"two");
    std::fs::rename(at.0.join("c"), at.0.join("d")).unwrap();
    let changes = compare(&mut picture, &at);
    assert_eq!(
        said(&changes),
        ["changed file a", "removed file c", "made file d"]
    );
    let [a, c, d] = &changes.list[..] else {
        panic!("three changes");
    };
    assert_eq!((a.before, a.after), (Some(Sha::of(b"one")), a.before));
    assert_eq!(
        (c.before, c.after, c.bytes),
        (Some(Sha::of(b"three")), None, None)
    );
    assert_eq!((d.before, d.after, d.bytes), (None, c.before, Some(5)));
    assert_eq!(compare(&mut picture, &at), Changes::default());
}

/// Folders and links, a folder its owner closed among them, and the order of
/// the paths as a list spells them. A closed folder is closed again.
/// Perturbation: order by the paths' bytes, and `a b` comes before `a!`.
#[test]
fn folders_links_and_the_order_of_paths() {
    let at = Folder::new("picture-kinds");
    let mut picture = taken(&at);
    std::fs::create_dir(at.0.join("shut")).unwrap();
    write(&at, "shut/in", b"x");
    mode(&at.0.join("shut"), 0o000);
    write(&at, "a b", b"");
    write(&at, "a!", b"");
    symlink("shut/in", at.0.join("l")).unwrap();
    let changes = compare(&mut picture, &at);
    assert_eq!(
        said(&changes),
        [
            "made file a!",
            "made file a b",
            "made link l",
            "made folder shut",
            "made file shut/in"
        ]
    );
    assert_eq!(changes.list[2].after, Some(Sha::of(b"shut/in")));
    assert_eq!(changes.list[3].bytes, None);
    let closed = std::fs::metadata(at.0.join("shut")).unwrap().permissions();
    assert_eq!(closed.mode() & 0o777, 0o000);
    std::fs::remove_file(at.0.join("l")).unwrap();
    symlink("elsewhere", at.0.join("l")).unwrap();
    assert_eq!(said(&compare(&mut picture, &at)), ["changed link l"]);
}

/// The picture of a lay is the list's, read from no file, and the walk agrees
/// with it. Perturbation: give a list's file no mode, and the first comparison
/// lists what did not change.
#[test]
fn the_lays_picture_agrees_with_the_folder() {
    let (store, from, to) = (
        Folder::new("picture-store"),
        Folder::new("picture-from"),
        Folder::new("picture-to"),
    );
    std::fs::create_dir(from.0.join("d")).unwrap();
    write(&from, "d/f", b"content");
    symlink("d/f", from.0.join("l")).unwrap();
    mode(&from.0.join("d/f"), 0o755);
    let mut store = Store::open(&store.fd(), 1 << 30).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let saved = store.save(&from.fd(), deadline).unwrap();
    let laid = store.lay(&to.fd(), saved.list, deadline).unwrap();
    let mut picture = Picture::of_list(&laid.entries);
    assert_eq!(compare(&mut picture, &to), Changes::default());
}

/// A file the time did not reach keeps its old picture and counts in
/// `unread`, a new one too, and both show in the next comparison. A name that
/// is gone is still seen to be gone. Perturbation: take an unread file's old
/// picture out, and it is listed as removed.
#[test]
fn an_unread_files_change_shows_in_the_next_list() {
    let at = Folder::new("picture-unread");
    write(&at, "old", b"one");
    write(&at, "gone", b"x");
    let mut picture = taken(&at);
    write(&at, "old", b"two");
    write(&at, "new", b"three");
    std::fs::remove_file(at.0.join("gone")).unwrap();
    let late = Clocks {
        read: Instant::now(),
        walk: Instant::now() + Duration::from_secs(60),
    };
    let changes = picture.compare(&at.fd(), late, &mut || {});
    assert_eq!(said(&changes), ["removed file gone"]);
    assert_eq!(changes.unread, 2);
    let next = compare(&mut picture, &at);
    assert_eq!(said(&next), ["made file new", "changed file old"]);
    assert_eq!(next.unread, 0);
}

/// A walk cut short calls nothing removed, and counts the files it did not
/// see. Perturbation: take a name not seen for a name removed.
#[test]
fn a_walk_cut_short_removes_nothing() {
    let at = Folder::new("picture-cut");
    write(&at, "a", b"1");
    write(&at, "b", b"2");
    let mut picture = taken(&at);
    std::fs::remove_file(at.0.join("a")).unwrap();
    let over = Clocks {
        read: Instant::now(),
        walk: Instant::now(),
    };
    let changes = picture.compare(&at.fd(), over, &mut || {});
    assert_eq!((changes.list.len(), changes.unread), (0, 2));
    assert!(changes.cut.is_some());
    assert_eq!(said(&compare(&mut picture, &at)), ["removed file a"]);
}

/// What a comparison did not reach is owed until it is read, and the next one
/// reads it first, so a time too short for every file leaves none out for good.
/// Perturbation: drop the unread set at the comparison's end.
#[test]
fn what_was_not_reached_is_owed() {
    let at = Folder::new("picture-owed");
    write(&at, "a", b"1");
    let late = Clocks {
        read: Instant::now(),
        walk: Instant::now() + Duration::from_secs(60),
    };
    let mut picture = Picture::default();
    picture.compare(&at.fd(), late, &mut || {});
    assert_eq!(picture.owed, BTreeSet::from([b"a".to_vec()]));
    assert_eq!(said(&compare(&mut picture, &at)), ["made file a"]);
    assert!(picture.owed.is_empty());
}

/// **A file too large for one comparison keeps no other one back**: it comes
/// after the others that are owed, once the clock cut its reading off, and of
/// two such files the one cut off less comes first. A folder lists its names in
/// no order of ours, so there are 32 of each kind, half of them made before the
/// large one and half after it. Perturbations: read the owed in the walk's order; read every one of
/// those cut off at once.
#[test]
fn a_file_the_clock_cuts_off_keeps_no_other_back() {
    let at = Folder::new("picture-large");
    let mut picture = Picture::default();
    let short = || Clocks {
        read: Instant::now() + Duration::from_millis(150),
        walk: Instant::now() + Duration::from_secs(60),
    };
    picture.owed.insert(b"a".to_vec());
    picture.begun.insert(b"a".to_vec(), 3);
    let mut small = Vec::new();
    let mut large = None;
    for n in 10..42 {
        if n == 26 {
            // Far more than the time below reads.
            let file = std::fs::File::create(at.0.join("a")).unwrap();
            file.set_len(1 << 40).unwrap();
            large = Some(file);
        }
        for (kind, begun) in [("b", None), ("c", Some(1))] {
            let name = format!("{kind}{n}");
            write(&at, &name, b"1");
            picture.owed.insert(name.clone().into_bytes());
            if let Some(times) = begun {
                picture.begun.insert(name.clone().into_bytes(), times);
            }
            small.push(format!("made file {name}"));
        }
    }
    small.sort();
    let changes = picture.compare(&at.fd(), short(), &mut || {});
    assert_eq!(said(&changes), small);
    assert_eq!(changes.unread, 1);
    assert_eq!(picture.begun, BTreeMap::from([(b"a".to_vec(), 4)]));
    large.unwrap().set_len(1).unwrap();
    assert_eq!(said(&compare(&mut picture, &at)), ["made file a"]);
    assert!(picture.begun.is_empty() && picture.owed.is_empty());
}

/// A write's comparison looks at its path and the folders on the way, and
/// nothing else. Perturbation: compare the whole folder, and `other` is
/// listed.
#[test]
fn a_writes_path_and_its_new_folders_alone() {
    let at = Folder::new("picture-path");
    std::fs::create_dir(at.0.join("kept")).unwrap();
    let mut picture = taken(&at);
    write(&at, "other", b"not the write's");
    std::fs::create_dir_all(at.0.join("kept/new/deep")).unwrap();
    write(&at, "kept/new/deep/f", b"written");
    let changes = picture.compare_path(&at.fd(), "kept/new/deep/f", far());
    assert_eq!(
        said(&changes),
        [
            "made folder kept/new",
            "made folder kept/new/deep",
            "made file kept/new/deep/f"
        ]
    );
    assert_eq!(changes.list[2].after, Some(Sha::of(b"written")));
    assert_eq!(
        picture
            .compare_path(&at.fd(), "kept/new/deep/f", far())
            .list,
        []
    );
    assert_eq!(said(&compare(&mut picture, &at)), ["made file other"]);
}
