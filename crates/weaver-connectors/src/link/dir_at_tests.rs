//! The partial's open on `link::dir_at` (#258's second review, the Planner's
//! points of 2026-11-30): a FIFO raced in at a partial's name is refused
//! without waiting, and a resumed partial is private before a byte is
//! appended.

use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use crate::link::dir_at::Dir;
use crate::link::setup_pull::open_partial;

fn dir(at: &Path) -> Dir {
    Dir::of(&std::fs::File::open(at).unwrap()).unwrap()
}

/// **A FIFO at a partial's name is refused without waiting**: with a FIFO
/// standing where the partial is opened and no reader on it, the open
/// returns within two seconds, an error, and blocks no thread.
///
/// Perturbation: open the partial without `O_NONBLOCK`, and the open waits
/// for a reader past the two seconds.
#[test]
fn a_fifo_at_a_partials_name_is_refused_without_waiting() {
    let place = crate::test_dir::tempdir().unwrap();
    let fifo = place.path().join("blob.incomplete");
    let c = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: `mkfifo` on a NUL-terminated path in the test's own folder.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let at = dir(place.path());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(open_partial(&at, "blob.incomplete", 0, false).map(|_| ()));
    });
    let got = rx.recv_timeout(Duration::from_secs(2));
    // A reader lets any open still waiting go, so no thread is left.
    let _reader = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(&fifo)
        .unwrap();
    let got = got.expect("the partial's open returned within two seconds");
    assert!(got.is_err(), "a FIFO was opened as the partial");
}

/// **A private partial resumed is made 0600 before a byte is appended**
/// (#276's review): a partial a plain pull left 0644 under its umask, opened
/// by the transfer to resume at its length, stands 0600 once opened, and
/// one opened by a plain pull keeps its mode.
///
/// Perturbation: set no mode on a resumed private partial, and it stands
/// 0644 while the transfer appends.
#[test]
fn a_private_partial_resumed_is_made_0600_before_a_byte_is_appended() {
    use std::os::unix::fs::PermissionsExt;
    let place = crate::test_dir::tempdir().unwrap();
    let partial = place.path().join("blob.incomplete");
    for (private, after) in [(false, 0o644), (true, 0o600)] {
        std::fs::write(&partial, b"abc").unwrap();
        std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o644)).unwrap();
        let file = open_partial(&dir(place.path()), "blob.incomplete", 3, private).unwrap();
        assert_eq!(
            file.metadata().unwrap().permissions().mode() & 0o777,
            after,
            "private {private}"
        );
    }
}
