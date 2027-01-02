//! Test-only: a folder that goes when its test ends, a failed one included
//! (#621). `tests/landlock.rs` takes this file by its path, so the crate has
//! one.

use std::path::{Path, PathBuf};

/// A folder that is removed when this drops, with all that stands in it.
pub(crate) struct Folder(PathBuf);

impl Folder {
    /// An empty folder at `path`, a leftover there removed. The guard stands
    /// before the folder does, so no failure after it can leave the folder.
    pub(crate) fn at(path: PathBuf) -> Self {
        let _ = std::fs::remove_dir_all(&path);
        let folder = Self(path);
        std::fs::create_dir_all(&folder.0).expect("the test's folder is made");
        folder
    }

    /// One under the temporary directory, named for this process.
    pub(crate) fn new(name: &str) -> Self {
        Self::at(std::env::temp_dir().join(format!("{name}-{}", std::process::id())))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

/// **A failed test leaves no folder**: one that panics with its folder full
/// has none after it. Perturbation: take the removal from the drop.
#[test]
fn a_failed_test_leaves_no_folder() {
    let at = std::env::temp_dir().join(format!("weaver-gate-folder-{}", std::process::id()));
    let path = at.clone();
    let failed = std::panic::catch_unwind(move || {
        let folder = Folder::at(path);
        std::fs::write(folder.join("file"), "x").unwrap();
        assert!(!folder.join("file").exists(), "this test fails on purpose");
    });
    assert!(failed.is_err());
    assert!(!at.exists());
}
