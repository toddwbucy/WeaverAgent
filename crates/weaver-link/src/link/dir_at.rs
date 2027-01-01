//! **A directory held by its descriptor** (#258's second review): walked
//! from a descriptor already held, one component at a time, each opened
//! without following a link, and every later operation on a name in it
//! (its metadata, an open, an unlink, a rename) made relative to the
//! descriptor. A directory swapped for a link between a check and an
//! operation is never followed, since no path is resolved again.

use std::ffi::{CString, OsStr};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

/// How many times a walk opens a component it made, or found made, before
/// it refuses: a folder gone again each time is not the walk's to chase.
const WALK_TRIES: u32 = 3;

/// **The mode of the inode `handle` holds, set**, whatever the handle's
/// kind, an `O_PATH` one included (which `fchmod` refuses): through its
/// `/proc/self/fd` entry, which names that inode and no path's.
pub fn set_mode(handle: &std::fs::File, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(
        format!("/proc/self/fd/{}", handle.as_raw_fd()),
        std::fs::Permissions::from_mode(mode),
    )
}

/// A directory, open.
pub struct Dir(OwnedFd);

/// **A place named through `..`** (#276's review), refused before any
/// walk: a place is reached by a walk that never follows a link and never
/// climbs (Spec 8.3).
#[derive(Debug)]
pub struct ThroughParent(pub String);

impl std::fmt::Display for ThroughParent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: a place named through `..` is not taken", self.0)
    }
}

impl std::error::Error for ThroughParent {}

/// Whether `path` has a `..` component.
pub fn through_parent(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

/// **The directory that holds `path`'s last component, walked as
/// [`open_place`] walks, and that component's name**: from `/` where the
/// path is absolute, else from the working directory, each parent opened by
/// `O_PATH` without following a link. A trailing slash names the same last
/// component, since a path's components drop it.
fn walk_to_last(path: &Path) -> anyhow::Result<(Dir, &OsStr)> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut names: Vec<&OsStr> = Vec::new();
    for component in path.components() {
        match component {
            Component::RootDir | Component::CurDir => {}
            Component::Normal(name) => names.push(name),
            _ => return Err(ThroughParent(path.display().to_string()).into()),
        }
    }
    let base = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_DIRECTORY)
        .open(if path.is_absolute() { "/" } else { "." })?;
    let Some((last, parents)) = names.split_last() else {
        anyhow::bail!("{}: names no directory below its start", path.display());
    };
    let parents: std::path::PathBuf = parents.iter().collect();
    let parent = Dir::of(&base)?
        .walk(&parents, Make::No)?
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    Ok((parent, last))
}

/// **What stands at `path`, its last component not followed** (#276's
/// review): the parents walked as [`open_place`] walks them, then the last
/// component's own status from that walk's descriptor, so a link reads as
/// a link with or without a trailing slash. `None` where nothing stands
/// there.
pub fn stat_place(path: &Path) -> anyhow::Result<Option<libc::stat>> {
    let (parent, last) = match walk_to_last(path) {
        Ok(walked) => walked,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    let c = c_name(last)?;
    // SAFETY: an all-zero `stat` is a valid value of the plain C struct,
    // which `fstatat` overwrites.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `fstatat` on a descriptor `parent` owns, a NUL-terminated
    // name and a `stat` this function owns; the result is checked.
    let r = unsafe {
        libc::fstatat(
            parent.0.as_raw_fd(),
            c.as_ptr(),
            &mut st,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if r != 0 {
        let e = io::Error::last_os_error();
        if e.kind() == io::ErrorKind::NotFound {
            return Ok(None);
        }
        return Err(e.into());
    }
    Ok(Some(st))
}

/// **The directory at `path`, no component of it followed through a link**
/// (#276's review): its parents walked by [`walk_to_last`], and the
/// directory itself opened `O_RDONLY` the same way, so a lock can be taken
/// on the descriptor and [`Dir::of`] walks on from it. A parent that is a
/// link, or not a directory, is a [`NotADirectory`] naming the path walked
/// to it; a path through `..` is a [`ThroughParent`].
pub fn open_place(path: &Path) -> anyhow::Result<std::fs::File> {
    let (parent, last) = walk_to_last(path)?;
    let c = c_name(last)?;
    // SAFETY: `openat` on a descriptor `parent` owns and a NUL-terminated
    // name; the result is checked before use.
    let fd = checked(unsafe {
        libc::openat(
            parent.0.as_raw_fd(),
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    })?;
    // SAFETY: `fd` was just returned by `openat` and is owned by nothing
    // else.
    Ok(std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
}

#[cfg(test)]
thread_local! {
    /// A test's lever: on this thread, a folder a walk makes is removed
    /// again at once, this many more times.
    static VANISH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// **A test's lever**: on the calling thread, the next `times` folders a
/// walk makes are removed again at once, as another process would.
#[cfg(test)]
pub(crate) fn vanish_made_folders(times: u32) {
    VANISH.with(|v| v.set(times));
}

#[cfg(test)]
fn vanish(at: &Dir, name: &CString) {
    if VANISH.with(|v| {
        let n = v.get();
        v.set(n.saturating_sub(1));
        n > 0
    }) {
        // SAFETY: `unlinkat` on a descriptor `at` owns and a
        // NUL-terminated name.
        unsafe { libc::unlinkat(at.0.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR) };
    }
}

/// What stands at a name, read without following a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A regular file of this many bytes.
    File(u64),
    /// A symbolic link.
    Link,
    /// Anything else: a directory, a device.
    Other,
}

/// **What a walk does with a missing folder.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// Nothing: the walk ends there, so a check makes nothing.
    No,
    /// Made as the umask makes it.
    Yes,
    /// Made 0700 and set 0755 once it stands, through its own descriptor,
    /// whatever the umask: the transfer's folders (Spec 8.3).
    Shared,
}

/// A walk that met something other than a directory on the way: the
/// components walked to it, for its message.
#[derive(Debug)]
pub struct NotADirectory(pub String);

impl std::fmt::Display for NotADirectory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} stands and is not a directory", self.0)
    }
}

impl std::error::Error for NotADirectory {}

fn c_name(name: &OsStr) -> io::Result<CString> {
    CString::new(name.as_bytes()).map_err(|_| io::Error::other("a name holds a NUL byte"))
}

fn checked(ret: libc::c_int) -> io::Result<libc::c_int> {
    if ret < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(ret)
    }
}

impl Dir {
    /// The descriptor the directory is open on, for a child's `fchdir`
    /// between its fork and its exec.
    pub fn raw_fd(&self) -> std::os::fd::RawFd {
        use std::os::fd::AsRawFd;
        self.0.as_raw_fd()
    }

    /// The directory `file` is open on, its descriptor duplicated.
    pub fn of(file: &std::fs::File) -> io::Result<Dir> {
        Ok(Dir(file.try_clone()?.into()))
    }

    /// This directory again, on a descriptor of its own, for a step that
    /// runs apart.
    pub fn try_clone(&self) -> io::Result<Dir> {
        Ok(Dir(self.0.try_clone()?))
    }

    /// **The directory at `rel` below this one**, each component a
    /// directory opened without following a link, by `O_PATH`, so a folder
    /// the box may search and not list is walked as by its path. `None`
    /// where a component is missing and `make` is `No`, so a check makes
    /// nothing; else a missing component is made as `make` says. A component that
    /// stands and is not a directory, a link among them, is a
    /// `NotADirectory` naming the path walked to it.
    pub fn walk(&self, rel: &Path, make: Make) -> anyhow::Result<Option<Dir>> {
        let mut at = Dir(self.0.try_clone()?);
        let mut walked = std::path::PathBuf::new();
        for component in rel.components() {
            let Component::Normal(name) = component else {
                anyhow::bail!("a directory's path is not of its shape");
            };
            walked.push(name);
            let c = c_name(name)?;
            // **A folder made and gone again is tried a bounded number of
            // times**, so a folder another process keeps removing ends the
            // walk with a refusal naming it, never a loop.
            let mut tries = 0;
            loop {
                tries += 1;
                if tries > WALK_TRIES {
                    anyhow::bail!(
                        "{} was made and was gone again {WALK_TRIES} times; it is left as it is",
                        walked.display()
                    );
                }
                // SAFETY: `openat` on a descriptor this value owns and a
                // NUL-terminated name; the result is checked before use.
                let fd = unsafe {
                    libc::openat(
                        at.0.as_raw_fd(),
                        c.as_ptr(),
                        libc::O_PATH | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                    )
                };
                if fd >= 0 {
                    // SAFETY: `fd` was just returned by `openat` and is
                    // owned by nothing else.
                    at = Dir(unsafe { OwnedFd::from_raw_fd(fd) });
                    break;
                }
                let e = io::Error::last_os_error();
                match e.raw_os_error() {
                    Some(libc::ENOENT) if make != Make::No => {
                        let mode = if make == Make::Shared { 0o700 } else { 0o777 };
                        // SAFETY: as the open above.
                        let made = unsafe { libc::mkdirat(at.0.as_raw_fd(), c.as_ptr(), mode) };
                        if made != 0 {
                            let e = io::Error::last_os_error();
                            if e.raw_os_error() != Some(libc::EEXIST) {
                                return Err(e.into());
                            }
                        } else if make == Make::Shared {
                            // Set through a descriptor of its own, opened
                            // without following a link, never by name.
                            // **By `O_PATH`** (#276's review), which needs
                            // no permission on the folder: a umask that
                            // takes the owner's read leaves it 0300, which
                            // an `O_RDONLY` open would be refused.
                            // SAFETY: as the open above.
                            let fd = checked(unsafe {
                                libc::openat(
                                    at.0.as_raw_fd(),
                                    c.as_ptr(),
                                    libc::O_PATH
                                        | libc::O_DIRECTORY
                                        | libc::O_NOFOLLOW
                                        | libc::O_CLOEXEC,
                                )
                            })?;
                            // SAFETY: `fd` was just returned by `openat`.
                            let folder = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
                            set_mode(&folder, 0o755)?;
                        }
                        #[cfg(test)]
                        vanish(&at, &c);
                    }
                    Some(libc::ENOENT) => return Ok(None),
                    Some(libc::ELOOP | libc::ENOTDIR) => {
                        return Err(NotADirectory(walked.display().to_string()).into());
                    }
                    _ => return Err(e.into()),
                }
            }
        }
        Ok(Some(at))
    }

    /// What stands at `name`, read without following a link; `None` where
    /// nothing does.
    pub fn standing(&self, name: &str) -> io::Result<Option<Standing>> {
        let c = c_name(OsStr::new(name))?;
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: `fstatat` writes the whole `stat` on success, which is
        // checked before it is read.
        let ret = unsafe {
            libc::fstatat(
                self.0.as_raw_fd(),
                c.as_ptr(),
                stat.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        };
        if ret != 0 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(libc::ENOENT) {
                Ok(None)
            } else {
                Err(e)
            };
        }
        // SAFETY: initialized by the successful call above.
        let stat = unsafe { stat.assume_init() };
        Ok(Some(match stat.st_mode & libc::S_IFMT {
            libc::S_IFREG => Standing::File(stat.st_size as u64),
            libc::S_IFLNK => Standing::Link,
            _ => Standing::Other,
        }))
    }

    /// `name` opened with `flags` (and `mode` where it is made), never
    /// following a link.
    pub fn open(
        &self,
        name: &str,
        flags: libc::c_int,
        mode: libc::mode_t,
    ) -> io::Result<std::fs::File> {
        let c = c_name(OsStr::new(name))?;
        // SAFETY: as `walk`'s open; the mode is passed as the variadic
        // argument `openat` reads only with `O_CREAT`.
        let fd = checked(unsafe {
            libc::openat(
                self.0.as_raw_fd(),
                c.as_ptr(),
                flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                libc::c_uint::from(mode),
            )
        })?;
        // SAFETY: `fd` was just returned by `openat` and is owned by
        // nothing else.
        Ok(std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    /// **The bytes free** on the file system this directory is on, from
    /// `fstatvfs`: what an unprivileged writer may use.
    pub fn free_space(&self) -> io::Result<u64> {
        let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: `fstatvfs` writes the whole struct on success, which is
        // checked before it is read.
        checked(unsafe { libc::fstatvfs(self.0.as_raw_fd(), stat.as_mut_ptr()) })?;
        // SAFETY: initialized by the successful call above.
        let stat = unsafe { stat.assume_init() };
        // The two members are `u64` on x86_64 with glibc, where the casts
        // change nothing, and narrower on other targets, where they widen.
        #[allow(
            clippy::unnecessary_cast,
            reason = "statvfs's f_bavail and f_frsize are not u64 on every target"
        )]
        let free = stat.f_bavail as u64 * stat.f_frsize as u64;
        Ok(free)
    }

    /// `name` unlinked.
    pub fn unlink(&self, name: &str) -> io::Result<()> {
        let c = c_name(OsStr::new(name))?;
        // SAFETY: as `walk`'s open.
        checked(unsafe { libc::unlinkat(self.0.as_raw_fd(), c.as_ptr(), 0) }).map(|_| ())
    }

    /// `from` renamed over `to`, both in this directory.
    pub fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        let (f, t) = (c_name(OsStr::new(from))?, c_name(OsStr::new(to))?);
        let fd = self.0.as_raw_fd();
        // SAFETY: as `walk`'s open.
        checked(unsafe { libc::renameat(fd, f.as_ptr(), fd, t.as_ptr()) }).map(|_| ())
    }

    /// `from` renamed to `to`, both in this directory, by `renameat2` with
    /// `flags`: `RENAME_NOREPLACE` refuses `EEXIST` where `to` stands, and
    /// `RENAME_EXCHANGE` swaps the two at once, `ENOENT` where either is
    /// missing.
    pub fn rename_with(&self, from: &str, to: &str, flags: libc::c_uint) -> io::Result<()> {
        let (f, t) = (c_name(OsStr::new(from))?, c_name(OsStr::new(to))?);
        let fd = self.0.as_raw_fd();
        // SAFETY: as `walk`'s open; both names are NUL-terminated and the
        // descriptor is this directory's own.
        checked(unsafe { libc::renameat2(fd, f.as_ptr(), fd, t.as_ptr(), flags) }).map(|_| ())
    }

    /// **This directory flushed to its disk**: opened again read-only
    /// through `.` (the held descriptor may be `O_PATH`, which `fsync`
    /// refuses), and synced, so a rename in it outlasts a crash.
    pub fn sync(&self) -> io::Result<()> {
        self.open(".", libc::O_RDONLY | libc::O_DIRECTORY, 0)?
            .sync_all()
    }

    /// **The target of the link at `name`**, read without following it;
    /// `None` where nothing stands there or what stands is not a link. A
    /// target that fills the whole buffer may be cut, and is read as no
    /// target, so a caller comparing it rewrites rather than trusts it; the
    /// system makes none past `PATH_MAX` less one byte, so none is cut.
    pub fn read_link(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let c = c_name(OsStr::new(name))?;
        let mut buf = vec![0u8; libc::PATH_MAX as usize];
        // SAFETY: `readlinkat` writes at most `buf.len()` bytes into `buf`
        // and returns how many it wrote, which is checked before use.
        let n = unsafe {
            libc::readlinkat(
                self.0.as_raw_fd(),
                c.as_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
            )
        };
        if n < 0 {
            let e = io::Error::last_os_error();
            return match e.raw_os_error() {
                Some(libc::ENOENT) | Some(libc::EINVAL) => Ok(None),
                _ => Err(e),
            };
        }
        let n = n as usize;
        if n >= buf.len() {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some(buf))
    }

    /// A symbolic link to `target` made at `name`.
    pub fn symlink(&self, target: &str, name: &str) -> io::Result<()> {
        let (t, n) = (c_name(OsStr::new(target))?, c_name(OsStr::new(name))?);
        // SAFETY: as `walk`'s open.
        checked(unsafe { libc::symlinkat(t.as_ptr(), self.0.as_raw_fd(), n.as_ptr()) }).map(|_| ())
    }
}
