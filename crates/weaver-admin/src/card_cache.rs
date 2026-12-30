//! **The card's cache in memory** (`weaver-admin-Spec` section 6): the driver
//! of a card keeps what it made of a program for the card, by default under
//! the home folder, which is on the state drive. Nothing that is no state goes
//! there (the operator's ruling of 2026-12-30), so the worker gets a folder in
//! memory for it, in a view of the mounts that is the worker's and its
//! children's alone. The kernel drops both with the last of them, so nothing
//! has to clean up after a forced end or a crash.

use std::ffi::CString;
use std::io::{Error, Result};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The folder's name in the agent's run directory. Outside the worker's view
/// it stands empty.
const FOLDER: &str = "card-cache";

/// The driver's variable for the folder, and the one for its size in bytes.
pub const PATH_VARIABLE: &str = "CUDA_CACHE_PATH";
pub const SIZE_VARIABLE: &str = "CUDA_CACHE_MAXSIZE";

/// What the driver may keep, below what the folder holds, so that it drops an
/// old entry before a write fails.
pub const KEPT_BYTES: u64 = 192 * 1024 * 1024;
const FOLDER_BYTES: u64 = 256 * 1024 * 1024;
const FOLDER_FILES: u64 = 4096;

/// **The empty folder in the run directory** that the worker's own is put
/// over, root's and closed. One that an ended run left is taken as it is.
pub fn make(run_directory: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let folder = run_directory.join(FOLDER);
    match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
        Err(why) if why.kind() != std::io::ErrorKind::AlreadyExists => Err(why),
        _ if std::fs::symlink_metadata(&folder)?.is_dir() => Ok(folder),
        _ => Err(Error::other("it stands and is no folder")),
    }
}

/// Takes the empty folder away. One that is not there is no fault.
pub fn remove(run_directory: &Path) -> Result<()> {
    match std::fs::remove_dir(run_directory.join(FOLDER)) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// What the child needs, made before the fork.
pub struct Laid {
    folder: CString,
    data: CString,
}

impl Laid {
    pub fn new(folder: &Path, uid: u32, gid: u32) -> Result<Self> {
        let data =
            format!("size={FOLDER_BYTES},nr_inodes={FOLDER_FILES},mode=0700,uid={uid},gid={gid}");
        Ok(Laid {
            folder: CString::new(folder.as_os_str().as_bytes())?,
            data: CString::new(data)?,
        })
    }

    /// **Gives the caller a view of the mounts of its own, with the folder in
    /// memory in it.** What the machine mounts or unmounts later still reaches
    /// that view, and nothing in it reaches the machine.
    ///
    /// # Safety
    /// For the child between fork and exec, while it is still root:
    /// async-signal-safe, allocating nothing.
    pub unsafe fn mount(&self) -> Result<()> {
        use nix::libc::{MS_NODEV, MS_NOEXEC, MS_NOSUID, MS_REC, MS_SLAVE, mount, unshare};
        use std::ptr::null;
        // SAFETY: three system calls on strings made before the fork.
        unsafe {
            if unshare(nix::libc::CLONE_NEWNS) == -1
                || mount(null(), c"/".as_ptr(), null(), MS_REC | MS_SLAVE, null()) == -1
                || mount(
                    c"tmpfs".as_ptr(),
                    self.folder.as_ptr(),
                    c"tmpfs".as_ptr(),
                    MS_NOSUID | MS_NODEV | MS_NOEXEC,
                    self.data.as_ptr().cast(),
                ) == -1
            {
                let why = Error::last_os_error();
                let said = b"weaver-admin: the card's cache cannot be put in memory\n";
                nix::libc::write(2, said.as_ptr().cast(), said.len());
                return Err(why);
            }
        }
        Ok(())
    }
}
