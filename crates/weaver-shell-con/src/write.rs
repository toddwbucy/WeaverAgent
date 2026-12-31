//! **`write_file`** (`weaver-shell-con-Spec` section 7, contract section 2.2):
//! the path resolved beneath the folder's descriptor with no link followed,
//! the bytes written to a temporary in pieces under the clock, synced, and
//! renamed over the last component. Whole or not at all.

use std::ffi::CString;
use std::os::fd::OwnedFd;
use std::time::Instant;

use nix::errno::Errno;
use nix::fcntl::{OFlag, OpenHow, ResolveFlag, openat, openat2, renameat};
use nix::sys::stat::{Mode, fchmod, mkdirat};
use nix::unistd::{UnlinkatFlags, fsync, unlinkat};
use sha2::{Digest, Sha256};

use crate::lines::{Answer, By, Fault, Head, Refusal, Tail};

/// The tool that writes, by the name the model calls. It runs no program, so it
/// has no config.
pub const WRITE_FILE: &str = "write_file";

/// The largest piece one `write` takes, the clock read before each.
const PIECE: usize = 1 << 20;

/// How a write ended short of its `result`.
enum Short {
    Refused(Refusal, String),
    Failed(String),
    Clock,
}

impl Short {
    /// `ENOSPC` and `EDQUOT` from any call are `folder_full`, a folder in
    /// memory answering the first and a quota the second; any other failure is
    /// `write_failed`.
    fn of(what: &str, errno: Errno) -> Short {
        if matches!(errno, Errno::ENOSPC | Errno::EDQUOT) {
            Short::Refused(Refusal::FolderFull, format!("{what}: the folder is full"))
        } else {
            Short::Failed(format!("{what}: {errno}"))
        }
    }

    fn path(why: &str) -> Short {
        Short::Refused(Refusal::PathRefused, why.to_string())
    }
}

/// **Carry out one `write_file`** beneath `work`, the path already judged by
/// its grammar (section 7, step 1). The folders this call made are removed
/// again where it ends short, so the path stands as it was.
pub fn write_file(work: &OwnedFd, id: &str, path: &str, bytes: &[u8], deadline: Instant) -> Answer {
    let mut made: Vec<(OwnedFd, CString)> = Vec::new();
    let outcome = write_beneath(work, id, path, bytes, deadline, &mut made);
    if outcome.is_err() {
        for (parent, name) in made.iter().rev() {
            let _ = unlinkat(parent, name.as_c_str(), UnlinkatFlags::RemoveDir);
        }
    }
    match outcome {
        Ok(sha256) => Answer::Wrote {
            id: id.to_string(),
            path: path.to_string(),
            bytes: bytes.len() as u64,
            sha256,
        },
        Err(Short::Refused(word, detail)) => Answer::refused(Some(id), word, detail),
        Err(Short::Failed(detail)) => Answer::errored(id, Fault::WriteFailed, detail),
        Err(Short::Clock) => Answer::Killed {
            id: id.to_string(),
            by: By::Clock,
            stdout: Head::default(),
            stderr: Tail::default(),
            wall_ms: 0,
        },
    }
}

fn write_beneath(
    work: &OwnedFd,
    id: &str,
    path: &str,
    bytes: &[u8],
    deadline: Instant,
    made: &mut Vec<(OwnedFd, CString)>,
) -> Result<String, Short> {
    let how = OpenHow::new()
        .flags(OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC)
        .resolve(
            ResolveFlag::RESOLVE_BENEATH
                | ResolveFlag::RESOLVE_NO_SYMLINKS
                | ResolveFlag::RESOLVE_NO_MAGICLINKS,
        );
    let (folders, last) = match path.rsplit_once('/') {
        Some((folders, last)) => (Some(folders), last),
        None => (None, path),
    };
    let mut here = openat(
        work,
        ".",
        OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| Short::of("the folder", errno))?;
    for component in folders.into_iter().flat_map(|folders| folders.split('/')) {
        let next = match openat2(&here, component, how) {
            Ok(fd) => fd,
            Err(Errno::ENOENT) => {
                match mkdirat(&here, component, Mode::from_bits_truncate(0o755)) {
                    Ok(()) => {
                        let parent =
                            nix::unistd::dup(&here).map_err(|errno| Short::of("dup", errno))?;
                        made.push((
                            parent,
                            CString::new(component).expect("no NUL in the grammar"),
                        ));
                    }
                    Err(Errno::EEXIST) => {}
                    Err(errno) => return Err(Short::of("mkdirat", errno)),
                }
                openat2(&here, component, how).map_err(|errno| match errno {
                    Errno::ENOTDIR | Errno::ELOOP | Errno::EXDEV => {
                        Short::path("a component of the path is not a folder")
                    }
                    errno => Short::of("openat2", errno),
                })?
            }
            Err(Errno::ENOTDIR | Errno::ELOOP | Errno::EXDEV) => {
                return Err(Short::path("a component of the path is not a folder"));
            }
            Err(errno) => return Err(Short::of("openat2", errno)),
        };
        here = next;
    }
    let temporary = format!(".weaver-write-{id}");
    let file = openat(
        &here,
        temporary.as_str(),
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::S_IRUSR | Mode::S_IWUSR,
    )
    .map_err(|errno| Short::of("the temporary", errno))?;
    let written = fill(&file, bytes, deadline).and_then(|()| {
        if Instant::now() >= deadline {
            return Err(Short::Clock);
        }
        renameat(&here, temporary.as_str(), &here, last).map_err(|errno| match errno {
            Errno::EISDIR | Errno::ENOTEMPTY | Errno::EEXIST | Errno::ENOTDIR => {
                Short::path("the path stands as a folder")
            }
            errno => Short::of("renameat", errno),
        })
    });
    if let Err(short) = written {
        let _ = unlinkat(&here, temporary.as_str(), UnlinkatFlags::NoRemoveDir);
        return Err(short);
    }
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// The temporary's mode set `0644` by `fchmod`, whatever the umask, then its
/// bytes in pieces of at most 1 MiB with the clock read before each, then
/// `fsync`.
fn fill(file: &OwnedFd, bytes: &[u8], deadline: Instant) -> Result<(), Short> {
    fchmod(file, Mode::from_bits_truncate(0o644)).map_err(|errno| Short::of("fchmod", errno))?;
    for piece in bytes.chunks(PIECE) {
        let mut rest = piece;
        while !rest.is_empty() {
            if Instant::now() >= deadline {
                return Err(Short::Clock);
            }
            match nix::unistd::write(file, rest) {
                Ok(0) => return Err(Short::Failed("write: no progress".to_string())),
                Ok(n) => rest = &rest[n..],
                Err(Errno::EINTR) => {}
                Err(errno) => return Err(Short::of("write", errno)),
            }
        }
    }
    fsync(file).map_err(|errno| Short::of("fsync", errno))
}

#[cfg(test)]
mod tests;
