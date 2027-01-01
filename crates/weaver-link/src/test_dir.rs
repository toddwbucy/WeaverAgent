//! **The suite's temporary directories**, each named for its creation,
//! `wwt-<Unix seconds>-<16 hex>`, under the system's temporary directory.
//! A test's directory is removed when the test ends, a panic included
//! (`TempDir`'s drop). A run that ends without unwinding (a suite stopped
//! mid-run, a kill) leaves its directories, so a later run's first
//! [`tempdir`] sweeps every directory of that shape older than [`STALE`]
//! that this account owns, as `fresh_store` sweeps the test databases
//! (#139). A directory of the shape kept on purpose is swept after six
//! hours, so rename it out of the shape to keep it. A test makes a
//! temporary directory only through [`tempdir`], which a guard in Weaver
//! Web's `src/test_dir.rs` holds. The integration tests under `tests/` are crates of
//! their own and keep `tempfile`'s names.
//!
//! **A test's socket stands in a [`socket_dir`]** (#170), of a shorter
//! shape, `wws<8 hex of the Unix seconds><6 hex>`, under the name
//! [`SOCKET`], since Linux holds a socket's path in 107 bytes: a root of
//! up to 87 bytes leaves room for the two, where the 31 bytes of
//! [`tempdir`]'s names and a socket's name of 10 left 64. The sweep knows
//! both shapes.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

/// The age past which the sweep removes a directory of the suite's shape,
/// longer than any suite runs.
const STALE: u64 = 6 * 3600;

/// **A test's temporary directory**, `tempfile::tempdir`'s in all but its
/// name and its mode, 0700, after the run's one sweep.
pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    static SWEPT: std::sync::Once = std::sync::Once::new();
    let at = unix_now();
    SWEPT.call_once(|| {
        let swept = sweep(&std::env::temp_dir(), at, STALE);
        if !swept.is_empty() {
            eprintln!("swept {} stale test directories: {swept:?}", swept.len());
        }
    });
    // **0700, whatever the umask**: tempfile makes a directory by the umask
    // where it is given no mode, and a connector's trust rule refuses a
    // folder others may enter (the brief of 2026-11-27, child 6), so a key
    // laid directly under a test's directory reads as one laid in a folder
    // of root's.
    tempfile::Builder::new()
        .prefix(&named(at))
        .rand_bytes(0)
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
}

/// The one name a test's socket takes in its [`socket_dir`].
pub const SOCKET: &str = "s";

/// **A directory for a test's socket** (#170): [`tempdir`]'s in all but
/// its shorter name, so a socket at [`SOCKET`] in it stays within the
/// path's bound under a temporary root of up to 87 bytes.
pub fn socket_dir() -> std::io::Result<tempfile::TempDir> {
    socket_dir_in(&std::env::temp_dir())
}

/// [`socket_dir`] under `root`. Six hex digits draw from fewer names than
/// sixteen, so a name another test took in the same second is drawn again.
fn socket_dir_in(root: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut tries = 0;
    loop {
        let at = unix_now();
        let made = tempfile::Builder::new()
            .prefix(&format!(
                "wws{at:08x}{}",
                &uuid::Uuid::new_v4().simple().to_string()[..6]
            ))
            .rand_bytes(0)
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir_in(root);
        match made {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 16 => tries += 1,
            made => return made,
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock after the epoch")
        .as_secs()
}

/// A directory's name for its creation at `at`.
fn named(at: u64) -> String {
    format!(
        "wwt-{at:010}-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..16]
    )
}

/// The Unix seconds a name carries, where it is `wwt-`, ten digits, `-`
/// and sixteen lowercase hex digits, or a socket directory's `wws` and
/// fourteen lowercase hex digits, the first eight the seconds.
fn dated(name: &str) -> Option<u64> {
    if let Some(hex) = name.strip_prefix("wws") {
        let shaped = hex.len() == 14 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        return if shaped {
            u64::from_str_radix(&hex[..8], 16).ok()
        } else {
            None
        };
    }
    let (secs, hex) = name.strip_prefix("wwt-")?.split_once('-')?;
    let shaped = secs.len() == 10
        && secs.bytes().all(|b| b.is_ascii_digit())
        && hex.len() == 16
        && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if shaped { secs.parse().ok() } else { None }
}

/// **The sweep**: every entry of `dir` whose name [`dated`] reads a time
/// from, more than `older_than` seconds before `at`, that is a directory
/// and not a link to one, and that this account owns, is removed with what
/// it holds, never following a link inside it. A failure is printed and
/// passed over. Answers the names removed.
fn sweep(dir: &Path, at: u64, older_than: u64) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    // SAFETY: geteuid takes nothing and cannot fail.
    let me = unsafe { libc::geteuid() };
    let mut swept = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(made) = dated(&name) else { continue };
        if at.saturating_sub(made) <= older_than {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_dir() || meta.uid() != me {
            continue;
        }
        match std::fs::remove_dir_all(entry.path()) {
            Ok(()) => swept.push(name),
            Err(e) => eprintln!("the sweep left the test directory {name}: {e}"),
        }
    }
    swept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A test's directory is named for its creation** under the system's
    /// temporary directory, and is gone once the test lets it go.
    ///
    /// Perturbation: answer `tempfile::tempdir()`, and the name has no date.
    #[test]
    fn a_test_directory_is_named_for_its_creation() {
        let before = unix_now();
        let dir = tempdir().unwrap();
        let after = unix_now();
        let path = dir.path().to_owned();
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        let name = path.file_name().unwrap().to_str().unwrap();
        let made = dated(name).unwrap_or_else(|| panic!("an undated name: {name}"));
        assert!(
            (before..=after).contains(&made),
            "{made} not in {before}..={after}"
        );
        assert!(path.is_dir());
        drop(dir);
        assert!(!path.exists(), "the directory outlived its test");
    }

    /// **The sweep removes only a stale directory of the suite's shape**:
    /// not one at the age bound, not a name of another shape (`tempfile`'s
    /// own, a test database's, a near miss), not a regular file of the
    /// shape, and not a link of the shape, whose target is left whole. A
    /// directory another account owns is passed over too, which a test
    /// cannot make without privilege.
    ///
    /// Perturbations: drop the age check, and the directory at the bound
    /// goes. Read the entry following links, and the link goes.
    #[test]
    fn the_sweep_removes_only_a_stale_directory_of_the_suites_shape() {
        let parent = tempdir().unwrap();
        let at = unix_now();
        let hex = "0123456789abcdef";
        let stale = format!("wwt-{:010}-{hex}", at - STALE - 1);
        let at_bound = format!("wwt-{:010}-{hex}", at - STALE);
        let old = at - STALE - 60;
        let stale_socket = format!("wws{:08x}abcdef", at - STALE - 1);
        let at_bound_socket = format!("wws{:08x}abcdef", at - STALE);
        let others = [
            ".tmpAbC123".to_owned(),
            format!("wwt_{old:010}_{hex}"),
            format!("wwt-{old:010}-0123456789ABCDEF"),
            format!("wwt-{old:010}-0123456789abcde"),
            format!("wwt-{old}0-{hex}"),
            format!("wws{old:08x}ABCDEF"),
            format!("wws{old:08x}abcde"),
            format!("wws{old:08x}abcdef0"),
        ];
        for name in [&stale, &at_bound, &stale_socket, &at_bound_socket]
            .into_iter()
            .chain(&others)
        {
            std::fs::create_dir(parent.path().join(name)).unwrap();
            std::fs::write(parent.path().join(name).join("held"), b"x").unwrap();
        }
        let file = format!("wwt-{old:010}-{}", "fedcba9876543210");
        std::fs::write(parent.path().join(&file), b"x").unwrap();
        let target = parent.path().join("target");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("held"), b"x").unwrap();
        let link = format!("wwt-{old:010}-{}", "00112233aabbccdd");
        std::os::unix::fs::symlink(&target, parent.path().join(&link)).unwrap();

        let swept = sweep(parent.path(), at, STALE);

        let mut swept = swept;
        swept.sort();
        let mut want = vec![stale.clone(), stale_socket.clone()];
        want.sort();
        assert_eq!(swept, want);
        assert!(!parent.path().join(&stale).exists());
        assert!(!parent.path().join(&stale_socket).exists());
        for kept in [&at_bound, &at_bound_socket, &file, &link]
            .into_iter()
            .chain(&others)
        {
            assert!(
                std::fs::symlink_metadata(parent.path().join(kept)).is_ok(),
                "{kept} was swept"
            );
        }
        assert!(
            target.join("held").exists(),
            "the link's target was emptied"
        );
    }

    /// **A test's socket binds under a temporary root of 85 bytes** (#170):
    /// a socket directory made under a root of exactly 85 bytes takes a
    /// socket at [`SOCKET`], and every socket a test binds or names under
    /// `src/` stands at that name in such a directory, no `.sock` name
    /// joined to a directory anywhere.
    ///
    /// Perturbations (measured 2026-11-29): name the socket directories as
    /// [`tempdir`]'s, and the bind fails, the path past its bound; join
    /// `trace.sock` again in the fake relay, and the guard names it. Run
    /// with a temporary root of 84 bytes, or one ending in `/`, the older
    /// padding panicked (measured 2026-11-29); this one binds at 86 and 85.
    #[test]
    fn a_tests_socket_binds_under_a_temporary_root_of_85_bytes() {
        // **A root padded to 85 bytes directly under the run's temporary
        // root** wherever that root is shorter (#258's review: padding
        // under a `tempdir` of its own fell back to the bare root when
        // that root was 53 to 84 bytes), owned so it goes with the test;
        // the run's own temporary root where it is already that long.
        // **A trailing `/` is dropped** (the Planner's note of 2026-11-29),
        // so the length counted is the path's, and the padding's name is
        // one character at least: a root of exactly 84 bytes would ask for
        // an empty name, so it pads to 86, within the socket directory's
        // bound of 87.
        let temporary: std::path::PathBuf = std::env::temp_dir().components().collect();
        let length = temporary.as_os_str().len();
        // A root of `/` takes no separator before the padding's name.
        let separator = usize::from(!temporary.as_os_str().as_encoded_bytes().ends_with(b"/"));
        let name = 85usize.saturating_sub(length + separator).max(1);
        let padded = (length < 85).then(|| {
            tempfile::Builder::new()
                .prefix("")
                .rand_bytes(name)
                .tempdir_in(&temporary)
                .unwrap()
        });
        let root = padded
            .as_ref()
            .map_or(temporary.clone(), |padded| padded.path().to_owned());
        let expected = if length < 85 {
            length + separator + name
        } else {
            length
        };
        assert_eq!(root.as_os_str().len(), expected, "{}", root.display());
        let dir = socket_dir_in(&root).unwrap();
        let socket = dir.path().join(SOCKET);
        let bound = std::os::unix::net::UnixListener::bind(&socket);
        assert!(
            bound.is_ok(),
            "{} ({} bytes): {:?}",
            socket.display(),
            socket.as_os_str().len(),
            bound.err()
        );
        let made = dated(dir.path().file_name().unwrap().to_str().unwrap());
        assert!(
            made.is_some(),
            "the sweep knows the socket directory's shape"
        );
    }
}
