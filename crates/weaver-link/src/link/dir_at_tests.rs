//! `link::dir_at` (#258's second review, the Planner's points of
//! 2026-11-30): a folder gone again each time it is made ends the walk with a
//! refusal naming it. The partial's open on it is the pull's, and its tests
//! stand with it.

use std::path::Path;

use crate::link::dir_at::{Dir, Make, vanish_made_folders};

fn dir(at: &Path) -> Dir {
    Dir::of(&std::fs::File::open(at).unwrap()).unwrap()
}

/// **A folder gone again each time it is made ends the walk**: with every
/// folder the walk makes removed again at once, ten times over, the walk
/// refuses naming the folder, after its three tries; with none removed, the
/// same walk makes both folders.
///
/// Perturbation: try a hundred times, and the walk outlasts the removals
/// and stands.
#[test]
fn a_folder_gone_again_each_time_ends_the_walk_with_a_refusal() {
    let place = crate::test_dir::tempdir().unwrap();
    let at = dir(place.path());
    vanish_made_folders(10);
    let refused = at.walk(Path::new("a/b"), Make::Yes);
    vanish_made_folders(0);
    let err = format!("{:#}", refused.err().expect("the walk refused"));
    assert!(
        err.contains("a was made and was gone again 3 times"),
        "{err}"
    );
    assert!(at.walk(Path::new("a/b"), Make::Yes).unwrap().is_some());
    assert!(place.path().join("a").join("b").is_dir());
}

/// The variable a child of [`a_shared_folder_stands_0755_under_a_umask_taking_the_owners_read`]
/// reads: the folder it walks in.
const UMASK_CHILD: &str = "WWT_DIR_AT_UMASK_CHILD";

/// **A shared folder stands 0755 whatever the umask** (#276's review): a
/// folder the walk makes as `Make::Shared` is made 0700 and set 0755
/// through a descriptor of its own. Under a umask that takes the owner's
/// read (0477) it is made 0300, so the descriptor must be one that needs no
/// permission on it. The umask is the process's, so the walk runs in a
/// child, this test binary again with this test alone, started under that
/// umask; the parent reads the modes the child left.
///
/// Perturbation: open the made folder `O_RDONLY` to set its mode, and the
/// child's walk is refused with `EACCES` and leaves `a` at 0300.
#[test]
fn a_shared_folder_stands_0755_under_a_umask_taking_the_owners_read() {
    use std::os::unix::fs::PermissionsExt;
    if let Some(place) = std::env::var_os(UMASK_CHILD) {
        dir(Path::new(&place))
            .walk(Path::new("a/b"), Make::Shared)
            .expect("the walk stands under the umask")
            .expect("the walk makes its folders");
        return;
    }
    let place = crate::test_dir::tempdir().unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child
        .args([
            "--exact",
            "link::dir_at_tests::a_shared_folder_stands_0755_under_a_umask_taking_the_owners_read",
            "--test-threads=1",
            "--nocapture",
        ])
        .env(UMASK_CHILD, place.path())
        .stdin(std::process::Stdio::null());
    // SAFETY: `umask` is async-signal-safe and touches no memory.
    unsafe {
        use std::os::unix::process::CommandExt;
        child.pre_exec(|| {
            libc::umask(0o477);
            Ok(())
        });
    }
    let out = child.output().unwrap();
    let mode = |rel: &str| {
        std::fs::symlink_metadata(place.path().join(rel))
            .map(|m| m.permissions().mode() & 0o7777)
            .ok()
    };
    assert!(
        out.status.success(),
        "the child's walk: {}\n{}\na stands {:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        mode("a").map(|m| format!("{m:o}"))
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("1 passed"),
        "the child ran the test: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(mode("a"), Some(0o755));
    assert_eq!(mode("a/b"), Some(0o755));
}

/// **A link's target is read without following it** (Spec 8.3, the pull's
/// duty): a link answers its target as written, a dangling one too; a
/// regular file, a folder and a missing name answer none; the longest
/// target the system makes, one byte short of `PATH_MAX`, is read whole.
///
/// Perturbation (measured 2026-12-10): read into a buffer of 256 bytes, and
/// the long link is read as none.
#[test]
fn a_links_target_is_read_without_following_it() {
    let place = crate::test_dir::tempdir().unwrap();
    std::fs::write(place.path().join("file"), b"x").unwrap();
    std::fs::create_dir(place.path().join("folder")).unwrap();
    std::os::unix::fs::symlink("../../blobs/abc", place.path().join("link")).unwrap();
    std::os::unix::fs::symlink("nowhere", place.path().join("dangling")).unwrap();
    let long = "a".repeat(libc::PATH_MAX as usize - 1);
    std::os::unix::fs::symlink(&long, place.path().join("long")).unwrap();
    let at = dir(place.path());
    assert_eq!(
        at.read_link("link").unwrap().as_deref(),
        Some(&b"../../blobs/abc"[..])
    );
    assert_eq!(
        at.read_link("dangling").unwrap().as_deref(),
        Some(&b"nowhere"[..])
    );
    for none in ["file", "folder", "missing"] {
        assert_eq!(at.read_link(none).unwrap(), None, "{none}");
    }
    assert_eq!(
        at.read_link("long").unwrap().as_deref(),
        Some(long.as_bytes())
    );
}

/// **Nothing stands at a place whose folder above is missing**: `stat_place`
/// answers `None`, as for a missing last name. Perturbation: pass the walk's
/// `NotFound` on as an error.
#[test]
fn a_place_under_a_missing_folder_is_none() {
    let place = crate::test_dir::tempdir().unwrap();
    let found = crate::link::dir_at::stat_place(&place.path().join("gone/leaf"));
    assert!(matches!(found, Ok(None)), "{:?}", found.err());
}
