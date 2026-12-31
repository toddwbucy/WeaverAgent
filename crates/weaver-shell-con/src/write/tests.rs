use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use super::*;
use crate::scratch::Folder;

const ID: &str = "0123456789abcdef";

fn write(work: &Folder, path: &str, bytes: &[u8]) -> Answer {
    write_file(
        &work.fd(),
        ID,
        path,
        bytes,
        Instant::now() + Duration::from_secs(5),
    )
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn word(answer: Answer) -> &'static str {
    match answer {
        Answer::Refused { word, .. } => word.word(),
        Answer::Errored { word, .. } => word.word(),
        Answer::Killed { by, .. } => by.word(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_write_lands_whole_with_its_folders_and_its_digest() {
    let work = Folder::new("write");
    let answer = write(&work, "src/pkg/solution.py", b"print(1)\n");
    let digest: String = Sha256::digest(b"print(1)\n")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        answer,
        Answer::Wrote {
            id: ID.into(),
            path: "src/pkg/solution.py".into(),
            bytes: 9,
            sha256: digest,
        }
    );
    let file = work.0.join("src/pkg/solution.py");
    assert_eq!(std::fs::read(&file).unwrap(), b"print(1)\n");
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        names(&work.0.join("src/pkg")),
        ["solution.py"],
        "no temporary is left"
    );
    // A second write replaces the first whole.
    assert!(matches!(
        write(&work, "src/pkg/solution.py", b"x"),
        Answer::Wrote { bytes: 1, .. }
    ));
    assert_eq!(std::fs::read(&file).unwrap(), b"x");
    assert!(matches!(
        write(&work, "empty", b""),
        Answer::Wrote { bytes: 0, .. }
    ));
}

/// Perturbation: drop `RESOLVE_NO_SYMLINKS` and the linked folder is written
/// through.
#[test]
fn no_link_is_followed_and_a_file_is_no_folder() {
    let work = Folder::new("write");
    let outside = Folder::new("outside");
    std::os::unix::fs::symlink(&outside.0, work.0.join("out")).unwrap();
    std::os::unix::fs::symlink("inside", work.0.join("rel")).unwrap();
    std::fs::create_dir(work.0.join("inside")).unwrap();
    std::fs::write(work.0.join("plain"), b"p").unwrap();
    for path in ["out/x", "rel/x", "plain/x", "plain/deeper/x"] {
        assert_eq!(word(write(&work, path, b"x")), "path_refused", "{path}");
    }
    assert!(names(&outside.0).is_empty());
    assert!(names(&work.0.join("inside")).is_empty());
    // The last component a link: the rename replaces the link, not its target.
    std::os::unix::fs::symlink(outside.0.join("target"), work.0.join("last")).unwrap();
    assert!(matches!(write(&work, "last", b"x"), Answer::Wrote { .. }));
    assert!(names(&outside.0).is_empty());
    assert!(
        std::fs::symlink_metadata(work.0.join("last"))
            .unwrap()
            .is_file()
    );
}

/// Perturbation: write in place of the rename, and the folder at the path is
/// opened as a file and fails another way, or a partial file stands.
#[test]
fn a_folder_at_the_path_refuses_and_the_path_stands_as_it_was() {
    let work = Folder::new("write");
    std::fs::create_dir_all(work.0.join("a/taken")).unwrap();
    std::fs::write(work.0.join("a/taken/keep"), b"k").unwrap();
    assert_eq!(word(write(&work, "a/taken", b"x")), "path_refused");
    assert_eq!(
        names(&work.0.join("a")),
        ["taken"],
        "the temporary is removed"
    );
    assert_eq!(names(&work.0.join("a/taken")), ["keep"]);
}

#[test]
fn the_clock_before_the_rename_leaves_nothing() {
    let work = Folder::new("write");
    let answer = write_file(&work.fd(), ID, "x/y", &[7u8; 3 << 20], Instant::now());
    assert_eq!(word(answer), "clock");
    assert_eq!(
        names(&work.0),
        Vec::<String>::new(),
        "the made folder and the temporary go"
    );
}

#[test]
fn a_standing_temporary_is_a_failed_write_and_is_kept() {
    let work = Folder::new("write");
    std::fs::write(work.0.join(format!(".weaver-write-{ID}")), b"other").unwrap();
    assert_eq!(word(write(&work, "f", b"x")), "write_failed");
    assert_eq!(
        std::fs::read(work.0.join(format!(".weaver-write-{ID}"))).unwrap(),
        b"other"
    );
    assert!(!work.0.join("f").exists());
}

/// Perturbation: take `ENOSPC` out of the pair, and a full folder in memory is
/// a failed write.
#[test]
fn a_full_folder_in_memory_and_a_met_quota_are_folder_full() {
    for errno in [Errno::ENOSPC, Errno::EDQUOT] {
        assert!(
            matches!(
                Short::of("write", errno),
                Short::Refused(Refusal::FolderFull, _)
            ),
            "{errno}"
        );
    }
    assert!(matches!(Short::of("write", Errno::EIO), Short::Failed(_)));
}
