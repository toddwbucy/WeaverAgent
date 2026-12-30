//! **The emptying of `/tmp` and `/dev/shm` at every end** (`weaver-shell-con-Spec`
//! section 6, step 5): a depth-first walk holding two descriptors at once,
//! `openat` with `O_NOFOLLOW|O_DIRECTORY` to go down and `openat` of `..` to
//! come back, stopping at the mount's root by device and inode, every removal
//! `unlinkat` beneath the descriptor in hand. No process of the request stands
//! to move an entry during it.

use std::ffi::CString;
use std::os::fd::OwnedFd;
use std::time::Instant;

use nix::dir::Dir;
use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, openat};
use nix::sys::stat::{FchmodatFlags, Mode, SFlag, fchmodat, fstat, fstatat};
use nix::unistd::{UnlinkatFlags, unlinkat};

/// **Empty the folder `root` names, by the deadline.** Each folder is made
/// `0700` before it is read, so one the request left `0555` or `0000` is
/// emptied: `fstatat` with `AT_SYMLINK_NOFOLLOW` judges the entry a folder and
/// `fchmodat` beneath the parent's descriptor sets the mode, nothing able to
/// swap the entry between the two. A folder is listed again until a listing
/// finds nothing, since a listing that removes as it reads may pass an entry.
pub fn empty(root: &OwnedFd, deadline: Instant) -> Result<(), String> {
    let fault = |what: &str, errno: Errno| format!("the emptying: {what}: {errno}");
    let top = fstat(root).map_err(|errno| fault("fstat", errno))?;
    let mut here = openat(
        root,
        ".",
        OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| fault("open", errno))?;
    loop {
        if Instant::now() >= deadline {
            return Err("the emptying passed its bound".to_string());
        }
        let listing = openat(
            &here,
            ".",
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|errno| fault("list", errno))?;
        let mut listing = Dir::from_fd(listing).map_err(|errno| fault("list", errno))?;
        let mut seen = false;
        let mut down: Option<CString> = None;
        for entry in listing.iter() {
            let entry = entry.map_err(|errno| fault("read", errno))?;
            let name = entry.file_name();
            if name == c"." || name == c".." {
                continue;
            }
            seen = true;
            if Instant::now() >= deadline {
                return Err("the emptying passed its bound".to_string());
            }
            let stat = fstatat(&here, name, AtFlags::AT_SYMLINK_NOFOLLOW)
                .map_err(|errno| fault("fstatat", errno))?;
            if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT != SFlag::S_IFDIR {
                unlinkat(&here, name, UnlinkatFlags::NoRemoveDir)
                    .map_err(|errno| fault("unlink", errno))?;
                continue;
            }
            fchmodat(&here, name, Mode::S_IRWXU, FchmodatFlags::FollowSymlink)
                .map_err(|errno| fault("chmod", errno))?;
            match unlinkat(&here, name, UnlinkatFlags::RemoveDir) {
                Ok(()) => {}
                Err(Errno::ENOTEMPTY | Errno::EEXIST) => {
                    down = Some(name.to_owned());
                    break;
                }
                Err(errno) => return Err(fault("rmdir", errno)),
            }
        }
        drop(listing);
        if let Some(name) = down {
            here = openat(
                &here,
                name.as_c_str(),
                OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty(),
            )
            .map_err(|errno| fault("down", errno))?;
            continue;
        }
        if seen {
            continue;
        }
        let stat = fstat(&here).map_err(|errno| fault("fstat", errno))?;
        if (stat.st_dev, stat.st_ino) == (top.st_dev, top.st_ino) {
            return Ok(());
        }
        here = openat(
            &here,
            "..",
            OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|errno| fault("up", errno))?;
    }
}

#[cfg(test)]
mod tests;
