//! **The walk of the folder** (`weaver-shell-con-Spec` section 11): every name
//! beneath the folder's descriptor, one at a time and with no link followed.
//! The save makes a list of what it meets, and the picture compares it with
//! what stood before the call.
//!
//! **No program runs while the folder is walked**, so nothing moves beneath it.
//! The folder is what the agent's programs wrote, a folder or a file that its
//! owner closed among it.

use std::ffi::{CStr, CString, OsStr};
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;

use nix::dir::Dir;
use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, OpenHow, ResolveFlag, openat, openat2};
use nix::libc;
use nix::sys::stat::{FileStat, Mode, SFlag, fstat, fstatat};

/// The longest path beneath the folder that one call opens.
pub(crate) const PATH_MOST: usize = 4095;

/// One name the walk met.
pub(crate) struct Met<'a> {
    /// The folder that holds it, open.
    pub dir: &'a OwnedFd,
    pub name: &'a CStr,
    /// Its path beneath the walked folder.
    pub path: Vec<u8>,
    pub stat: FileStat,
}

/// Who walks: what is done with each name, and what a failure is.
pub(crate) trait Visitor {
    type Error;

    /// A call of the walk's own failed on `what`.
    fn fault(&self, what: &'static str, errno: Errno) -> Self::Error;

    /// Before each name is looked at.
    fn before(&mut self) -> Result<(), Self::Error>;

    /// A name whose path is past `PATH_MOST`, which is not looked at.
    fn too_long(&mut self, path: &[u8]) -> Result<(), Self::Error>;

    fn met(&mut self, met: Met<'_>) -> Result<(), Self::Error>;
}

/// One step of the walk. The stack stands in place of recursion, since a
/// program can make folders deeper than the program's stack.
enum Work {
    Visit(Vec<u8>, u32),
    /// Give a folder its own mode back, once all beneath it has been read.
    Restore(Vec<u8>, u32),
}

/// **Walk every name beneath `folder`.** A folder that its owner closed is
/// opened for the walk and given its mode back, on a failure too.
pub(crate) fn walk<V: Visitor>(folder: &OwnedFd, visitor: &mut V) -> Result<(), V::Error> {
    let mode = fstat(folder)
        .map_err(|errno| visitor.fault("the folder", errno))?
        .st_mode
        & 0o7777;
    let mut work = vec![Work::Visit(Vec::new(), mode)];
    let mut outcome = Ok(());
    while let Some(next) = work.pop() {
        match next {
            Work::Restore(path, mode) => {
                let restored = set_mode(folder, &path, mode)
                    .map_err(|errno| visitor.fault("a folder's mode", errno));
                outcome = outcome.and(restored);
            }
            // After a failure only the modes are left to do.
            Work::Visit(..) if outcome.is_err() => {}
            Work::Visit(path, mode) => {
                outcome = visit(folder, &path, mode, visitor, &mut work);
            }
        }
    }
    outcome
}

/// Read one folder's names, and leave each folder among them on the stack.
fn visit<V: Visitor>(
    folder: &OwnedFd,
    path: &[u8],
    mode: u32,
    visitor: &mut V,
    work: &mut Vec<Work>,
) -> Result<(), V::Error> {
    // Listing takes read, and opening what is in it takes search. The mode
    // comes back once all beneath has been read.
    if mode & 0o500 != 0o500 {
        set_mode(folder, path, mode | 0o500)
            .map_err(|errno| visitor.fault("a folder's mode", errno))?;
        work.push(Work::Restore(path.to_vec(), mode));
    }
    let dir = if path.is_empty() {
        reading(folder, ".")
    } else {
        beneath(folder, path, OFlag::O_RDONLY | OFlag::O_DIRECTORY)
    }
    .map_err(|errno| visitor.fault("a folder", errno))?;
    for name in names(&dir).map_err(|errno| visitor.fault("a folder's listing", errno))? {
        visitor.before()?;
        let mut child = path.to_vec();
        if !child.is_empty() {
            child.push(b'/');
        }
        child.extend_from_slice(name.to_bytes());
        if child.len() > PATH_MOST {
            visitor.too_long(&child)?;
            continue;
        }
        let stat = fstatat(&dir, name.as_c_str(), AtFlags::AT_SYMLINK_NOFOLLOW)
            .map_err(|errno| visitor.fault("a name", errno))?;
        if kind(&stat) == SFlag::S_IFDIR {
            work.push(Work::Visit(child.clone(), stat.st_mode & 0o7777));
        }
        visitor.met(Met {
            dir: &dir,
            name: &name,
            path: child,
            stat,
        })?;
    }
    Ok(())
}

pub(crate) fn kind(stat: &FileStat) -> SFlag {
    SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT
}

/// A folder open for reading.
pub(crate) fn reading(dir: &OwnedFd, name: &str) -> Result<OwnedFd, Errno> {
    openat(
        dir,
        name,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
}

/// Open the whole path beneath the folder, with no link followed.
pub(crate) fn beneath(folder: &OwnedFd, path: &[u8], flags: OFlag) -> Result<OwnedFd, Errno> {
    let how = OpenHow::new().flags(flags | OFlag::O_CLOEXEC).resolve(
        ResolveFlag::RESOLVE_BENEATH
            | ResolveFlag::RESOLVE_NO_SYMLINKS
            | ResolveFlag::RESOLVE_NO_MAGICLINKS,
    );
    openat2(folder, OsStr::from_bytes(path), how)
}

/// Set the mode of what stands at `path` beneath the folder, the folder itself
/// for the empty path. The mode goes through a descriptor, so it reaches a
/// folder that its owner can neither read nor search.
fn set_mode(folder: &OwnedFd, path: &[u8], mode: u32) -> Result<(), Errno> {
    let opened;
    let fd = if path.is_empty() {
        folder
    } else {
        opened = beneath(folder, path, OFlag::O_PATH | OFlag::O_NOFOLLOW)?;
        &opened
    };
    // SAFETY: the descriptor is open and the path is an empty C string.
    let set = unsafe {
        libc::syscall(
            libc::SYS_fchmodat2,
            fd.as_raw_fd(),
            c"".as_ptr(),
            mode as libc::mode_t,
            libc::AT_EMPTY_PATH,
        )
    };
    Errno::result(set).map(drop)
}

/// A file of the folder open for reading, its owner's read bit given for the
/// open alone where the mode lacks it.
pub(crate) fn open_file(folder: &OwnedFd, path: &[u8], mode: u32) -> Result<File, Errno> {
    let closed = mode & 0o400 == 0;
    if closed {
        set_mode(folder, path, mode | 0o400)?;
    }
    let opened = beneath(
        folder,
        path,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
    );
    if closed {
        set_mode(folder, path, mode)?;
    }
    opened.map(File::from)
}

/// Every name in a folder but `.` and `..`, read whole before any is used.
pub(crate) fn names(dir: &OwnedFd) -> Result<Vec<CString>, Errno> {
    let mut listing = Dir::from_fd(reading(dir, ".")?)?;
    let mut names = Vec::new();
    for entry in listing.iter() {
        let entry = entry?;
        let name = entry.file_name();
        if name != c"." && name != c".." {
            names.push(name.to_owned());
        }
    }
    Ok(names)
}
