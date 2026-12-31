//! **The verified blobs, remembered in the models place** (Spec 8.3): a
//! hidden file, `.weaver-verified`, at the place's root, so the memory
//! travels with the disk. Each blob the transfer hashed to its SHA-256, or
//! placed on a match, is kept by its path under the root, its size, device,
//! inode, modification and change times and SHA-256. A later transfer takes
//! a blob whose size, device, inode and times are the remembered ones, under
//! the same SHA-256, as found without reading it; any of them differing, the
//! blob is hashed again. The change time is kept because a writer can put a
//! modification time back and cannot set a change time.
//!
//! **The memory is a help and never a source**: a file missing, unreadable,
//! of no shape, or standing as anything but a regular file reads as an
//! empty memory, so the worst it costs is a hash. It is written whole beside
//! itself, without following a link, set 0644, and renamed over the old.

use std::collections::BTreeMap;
use std::fs::Metadata;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The memory's name at the models place's root.
pub const NAME: &str = ".weaver-verified";

/// The largest memory read: far past the entries a place holds.
const BOUND: u64 = 4 * 1024 * 1024;

/// One blob's identity as it stood when it was verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    bytes: u64,
    dev: u64,
    inode: u64,
    mtime: i64,
    mtime_nsec: i64,
    ctime: i64,
    ctime_nsec: i64,
    sha256: String,
}

impl Entry {
    fn of(meta: &Metadata, sha256: &str) -> Entry {
        Entry {
            bytes: meta.len(),
            dev: meta.dev(),
            inode: meta.ino(),
            mtime: meta.mtime(),
            mtime_nsec: meta.mtime_nsec(),
            ctime: meta.ctime(),
            ctime_nsec: meta.ctime_nsec(),
            sha256: sha256.to_owned(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Memory {
    blobs: BTreeMap<String, Entry>,
}

/// **The memory of one models place**, read once and written at the end.
#[derive(Debug)]
pub struct Verified {
    root: PathBuf,
    memory: Memory,
    changed: bool,
}

impl Verified {
    /// The memory at `root`, or an empty one where none can be read.
    pub fn read(root: &Path) -> Verified {
        let memory = read_memory(&root.join(NAME)).unwrap_or_else(|why| {
            tracing::info!("{NAME}: {why}; every blob found is hashed");
            Memory::default()
        });
        Verified {
            root: root.to_owned(),
            memory,
            changed: false,
        }
    }

    fn key(&self, blob: &Path) -> Option<String> {
        Some(blob.strip_prefix(&self.root).ok()?.to_str()?.to_owned())
    }

    /// **Whether `blob`, standing as `meta`, is remembered verified under
    /// `sha256`**: its size, device, inode and times the remembered.
    pub fn knows(&self, blob: &Path, meta: &Metadata, sha256: &str) -> bool {
        self.key(blob)
            .and_then(|key| self.memory.blobs.get(&key))
            .is_some_and(|entry| *entry == Entry::of(meta, sha256))
    }

    /// **`blob`, standing as `meta`, verified under `sha256`**.
    pub fn remember(&mut self, blob: &Path, meta: &Metadata, sha256: &str) {
        if let Some(key) = self.key(blob) {
            let entry = Entry::of(meta, sha256);
            if self.memory.blobs.get(&key) != Some(&entry) {
                self.memory.blobs.insert(key, entry);
                self.changed = true;
            }
        }
    }

    /// **The memory written**, where it changed: entries whose blob no
    /// longer stands are dropped, then the whole is written beside the file
    /// and renamed over it.
    pub fn write(&mut self) -> std::io::Result<()> {
        if !self.changed {
            return Ok(());
        }
        let root = self.root.clone();
        self.memory
            .blobs
            .retain(|key, _| std::fs::symlink_metadata(root.join(key)).is_ok_and(|m| m.is_file()));
        let staged = self.root.join(format!("{NAME}.incomplete"));
        // **Opened without waiting** (#276's review): a FIFO standing at the
        // staged name, with no reader, fails the open (`ENXIO`) rather than
        // blocking it, and anything else not a regular file is refused below.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&staged)?;
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::other(
                "the staged memory is not a regular file",
            ));
        }
        file.write_all(&serde_json::to_vec(&self.memory).map_err(std::io::Error::other)?)?;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
        file.sync_all()?;
        std::fs::rename(&staged, self.root.join(NAME))?;
        self.changed = false;
        Ok(())
    }
}

fn read_memory(path: &Path) -> Result<Memory, String> {
    let file = match std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Memory::default()),
        Err(e) => return Err(e.to_string()),
    };
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("it is not a regular file".to_owned());
    }
    if meta.len() > BOUND {
        return Err(format!("it holds more than {BOUND} bytes"));
    }
    let mut text = Vec::new();
    file.take(BOUND)
        .read_to_end(&mut text)
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&text).map_err(|e| format!("it is of no shape: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A blob is known only as it stood when it was remembered**: a
    /// written memory is read back, a blob whose modification time moved is
    /// not known, and a memory of no shape reads as empty.
    #[test]
    fn a_blob_is_known_only_as_it_stood() {
        let dir = crate::test_dir::tempdir().unwrap();
        let root = dir.path();
        let blob = root.join("b");
        std::fs::write(&blob, b"bytes").unwrap();
        let meta = std::fs::metadata(&blob).unwrap();
        let mut v = Verified::read(root);
        assert!(!v.knows(&blob, &meta, "s"));
        v.remember(&blob, &meta, "s");
        v.write().unwrap();
        assert_eq!(
            std::fs::metadata(root.join(NAME))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
        let v = Verified::read(root);
        assert!(v.knows(&blob, &meta, "s"));
        assert!(!v.knows(&blob, &meta, "t"), "another SHA-256");
        let moved = std::fs::File::options().write(true).open(&blob).unwrap();
        moved
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        assert!(!v.knows(&blob, &std::fs::metadata(&blob).unwrap(), "s"));
        std::fs::write(root.join(NAME), b"not json").unwrap();
        assert!(!Verified::read(root).knows(&blob, &meta, "s"));
    }

    /// **A blob written again in place is not known** (Spec 8.3): the same
    /// inode, the same size and the modification time put back still leave
    /// its change time moved.
    ///
    /// Perturbation: leave the change time out of the entry, and the
    /// rewritten blob is known.
    #[test]
    fn a_blob_written_again_with_its_mtime_put_back_is_not_known() {
        let dir = crate::test_dir::tempdir().unwrap();
        let root = dir.path();
        let blob = root.join("b");
        std::fs::write(&blob, b"bytes").unwrap();
        let meta = std::fs::metadata(&blob).unwrap();
        let mut v = Verified::read(root);
        v.remember(&blob, &meta, "s");
        // Past the file system's timestamp step.
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::write(&blob, b"other").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&blob)
            .unwrap()
            .set_modified(meta.modified().unwrap())
            .unwrap();
        let now = std::fs::metadata(&blob).unwrap();
        assert_eq!(
            (now.ino(), now.len(), now.mtime(), now.mtime_nsec()),
            (meta.ino(), meta.len(), meta.mtime(), meta.mtime_nsec())
        );
        assert!(!v.knows(&blob, &now, "s"));
    }

    /// **A memory written without the device and change time knows nothing**:
    /// its blobs are hashed once more, and the next write replaces it.
    ///
    /// Perturbation: default the new members when a memory lacks them and
    /// compare only the old, and the old entry is known.
    #[test]
    fn a_memory_of_the_earlier_shape_knows_nothing_and_is_written_over() {
        let dir = crate::test_dir::tempdir().unwrap();
        let root = dir.path();
        let blob = root.join("b");
        std::fs::write(&blob, b"bytes").unwrap();
        let meta = std::fs::metadata(&blob).unwrap();
        let earlier = serde_json::json!({"blobs": {"b": {
            "bytes": meta.len(),
            "inode": meta.ino(),
            "mtime": meta.mtime(),
            "mtime_nsec": meta.mtime_nsec(),
            "sha256": "s",
        }}});
        std::fs::write(root.join(NAME), earlier.to_string()).unwrap();
        let mut v = Verified::read(root);
        assert!(!v.knows(&blob, &meta, "s"));
        v.remember(&blob, &meta, "s");
        v.write().unwrap();
        assert!(Verified::read(root).knows(&blob, &meta, "s"));
    }

    /// **A FIFO at the staged name fails the write without waiting**
    /// (#276's review): with a FIFO standing at `.weaver-verified.incomplete`
    /// and no reader, a changed memory's write returns within two seconds,
    /// an error, and blocks no thread.
    ///
    /// Perturbation: open the staged memory without `O_NONBLOCK`, and the
    /// write waits for a reader past the two seconds.
    #[test]
    fn a_fifo_at_the_staged_name_fails_the_write_without_waiting() {
        let dir = crate::test_dir::tempdir().unwrap();
        let root = dir.path().to_owned();
        let fifo = root.join(format!("{NAME}.incomplete"));
        let c = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: `mkfifo` on a NUL-terminated path in the test's own folder.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let blob = root.join("b");
        std::fs::write(&blob, b"bytes").unwrap();
        let meta = std::fs::metadata(&blob).unwrap();
        let mut v = Verified::read(&root);
        v.remember(&blob, &meta, "s");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(v.write());
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(2));
        // A reader lets any open still waiting go, so no thread is left.
        let _reader = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo)
            .unwrap();
        let got = got.expect("the memory's write returned within two seconds");
        assert!(got.is_err(), "a FIFO was written as the staged memory");
    }
}
