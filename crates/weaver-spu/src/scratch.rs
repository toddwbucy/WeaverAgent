//! Test-only: a scratch path that is removed when its test ends, a failed one
//! included. The integration tests take this file by its path.

use std::path::{Path, PathBuf};

/// A file or a folder that is removed when this drops.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    /// Holds `path`, a leftover there removed. It makes nothing, so it stands
    /// before the file or the folder does.
    pub(crate) fn at(path: PathBuf) -> Self {
        remove(&path);
        Self(path)
    }

    /// `name` under the temporary directory.
    pub(crate) fn new(name: String) -> Self {
        Self::at(std::env::temp_dir().join(name))
    }
}

/// Removes a folder with all in it, or a file or a link alone.
fn remove(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => drop(std::fs::remove_dir_all(path)),
        Ok(_) => drop(std::fs::remove_file(path)),
        Err(_) => {}
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A failed test's log is shown before it goes.
        if std::thread::panicking()
            && self.0.extension().is_some_and(|kind| kind == "log")
            && let Ok(bytes) = std::fs::read(&self.0)
        {
            eprintln!("{}:\n{}", self.0.display(), String::from_utf8_lossy(&bytes));
        }
        remove(&self.0);
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

/// **A failed test leaves nothing**: one that panics with its folder full has
/// no folder after it. Perturbation: take the removal from the drop.
#[test]
fn a_failed_test_leaves_no_scratch() {
    let at = std::env::temp_dir().join(format!("weaver-spu-scratch-{}", std::process::id()));
    let path = at.clone();
    let failed = std::panic::catch_unwind(move || {
        let folder = Scratch::at(path);
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        assert!(!folder.join("inner").exists(), "this test fails on purpose");
    });
    assert!(failed.is_err());
    assert!(!at.exists());
}
