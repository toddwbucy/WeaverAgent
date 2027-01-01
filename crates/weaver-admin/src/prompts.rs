//! **The kept copies of the prompts `install-state` entered**, `prompts/` in the
//! territory, and **`read-prompt`**, which reads back the prompt the published
//! manifest makes the next load seat, per `weaver-admin-Spec` sections 4 and 9.
//!
//! `prompts/` is `root:weaver-<agent>-admin 0750` and each copy in it,
//! `prompts/<sha256>`, is `0640`, judged as `save-points/` and a published
//! save point are. This crate alone writes it (`install-state`, under the
//! invocation lock) and reads it (`read-prompt`). A read takes no lock and
//! writes nothing.

use std::io::Read as _;
use std::os::fd::{AsFd, BorrowedFd};

use sha2::Digest as _;
use weaver_types::{LifecycleAnswer, LifecycleRefusal};

use crate::save_points::{self, LinePrompt, Owner};

/// The territory's entry holding the kept copies.
pub const PROMPTS: &str = "prompts";

/// **A prompt's bytes**: at most 32768, the bound `install-state`'s frame admits
/// (`weaver-admin-Spec` section 4, #743): its escaped form is at most
/// [`weaver_types::PROMPT_ESCAPED_BOUND`], and its raw bytes are never more,
/// so no copy this crate lays is past it.
pub const PROMPT_BOUND: u64 = weaver_types::PROMPT_ESCAPED_BOUND as u64;

/// **A kept copy's bytes as read**: at most 262144, the frame
/// `install-state` admitted before #743, so a copy an earlier build kept
/// still reads back (`weaver-admin-operator-contract` section 8.12's
/// `prompt`) though no seed lays one past [`PROMPT_BOUND`] now.
pub const PROMPT_READ_BOUND: u64 = 262_144;

/// What `prompts/` keeps of one digest.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// The copy stands, judged, and its bytes digest to its name.
    Held(Vec<u8>),
    /// `prompts/` or the copy does not stand.
    Unkept,
}

/// **`read-prompt`**, per `weaver-admin-Spec` section 4: the manifest's latest
/// line, the one of highest ordinal, and its `prompt`. Answers the answer and
/// the bytes that follow it on standard output, which are empty but for
/// `PromptHeld`.
///
/// - No manifest, an empty one, or a latest line holding `null`: `NoPrompt`.
/// - A latest line with no `prompt` member: `PromptUnknown`, since admin holds
///   no digest of what its state may hold.
/// - A digest whose copy stands and digests to its name: `PromptHeld`, then
///   exactly the copy's bytes.
/// - A digest whose copy is not kept: `PromptUnkept`.
///
/// A manifest that does not read, and a copy or `prompts/` that stands and
/// does not judge, refuse `BoundaryUnverified`.
pub fn read_prompt(
    save_points_dir: BorrowedFd<'_>,
    territory: BorrowedFd<'_>,
    file_owner: (u32, u32),
    owner: Owner,
) -> Result<(LifecycleAnswer, Vec<u8>), LifecycleRefusal> {
    let lines = save_points::read_manifest(save_points_dir, owner)?;
    let Some(latest) = lines.iter().max_by_key(|line| line.ordinal) else {
        return Ok((LifecycleAnswer::NoPrompt, Vec::new()));
    };
    let save_point = latest.name.clone();
    match &latest.prompt {
        LinePrompt::Null => Ok((LifecycleAnswer::NoPrompt, Vec::new())),
        LinePrompt::Absent => Ok((LifecycleAnswer::PromptUnknown { save_point }, Vec::new())),
        LinePrompt::Digest(sha256) => match read_kept(territory, file_owner, sha256)? {
            Kept::Held(bytes) => Ok((
                LifecycleAnswer::PromptHeld {
                    sha256: sha256.clone(),
                    bytes: bytes.len() as u64,
                    save_point,
                },
                bytes,
            )),
            Kept::Unkept => Ok((
                LifecycleAnswer::PromptUnkept {
                    sha256: sha256.clone(),
                    save_point,
                },
                Vec::new(),
            )),
        },
    }
}

/// **The kept copy of `sha256`**, read through the territory's descriptor and
/// never a path: `prompts/` opened beneath it with no link followed and judged
/// a directory, `file_owner`'s uid, the access group, mode `0750` and no
/// access-control entry beyond it; then `prompts/<sha256>` opened beneath that,
/// judged a regular file, `file_owner`'s uid, the access group, mode `0640`, no
/// access-control entry, within [`PROMPT_READ_BOUND`], and its bytes digesting to
/// its name. An entry that does not stand is [`Kept::Unkept`]; one that stands
/// and does not judge refuses `BoundaryUnverified`, naming why on standard
/// error.
pub fn read_kept(
    territory: BorrowedFd<'_>,
    file_owner: (u32, u32),
    sha256: &str,
) -> Result<Kept, LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let refuse = |why: String| {
        diag!("weaver-admin: the territory's {PROMPTS}/ {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    // **A digest is a name only in its own form**, so nothing else reaches
    // the directory as a path.
    if !weaver_types::is_sha256_hex(sha256) {
        return Err(refuse(format!(
            "is asked for {sha256:?}, which is no sha256"
        )));
    }
    let directory = match nix::fcntl::openat(
        territory,
        PROMPTS,
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_DIRECTORY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(nix::errno::Errno::ENOENT) => return Ok(Kept::Unkept),
        Err(e) => return Err(refuse(format!("does not open as a directory: {e}"))),
    };
    let metadata = std::fs::File::from(
        nix::unistd::dup(directory.as_fd())
            .map_err(|e| refuse(format!("does not duplicate: {e}")))?,
    )
    .metadata()
    .map_err(|e| refuse(format!("does not stat: {e}")))?;
    if metadata.uid() != file_owner.0 {
        return Err(refuse("is not root's".into()));
    }
    if metadata.gid() != file_owner.1 {
        return Err(refuse("is not grouped to the access group".into()));
    }
    if metadata.mode() & 0o7777 != 0o750 {
        return Err(refuse("is not mode 0750".into()));
    }
    judge_entries(directory.as_fd(), "", &refuse)?;
    let fd = match nix::fcntl::openat(
        directory.as_fd(),
        sha256,
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_NONBLOCK
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(nix::errno::Errno::ENOENT) => return Ok(Kept::Unkept),
        Err(e) => return Err(refuse(format!("{sha256} does not open: {e}"))),
    };
    let mut file = std::fs::File::from(fd);
    let metadata = file
        .metadata()
        .map_err(|e| refuse(format!("{sha256} does not stat: {e}")))?;
    if !metadata.is_file() {
        return Err(refuse(format!("{sha256} is not a regular file")));
    }
    if metadata.uid() != file_owner.0 {
        return Err(refuse(format!("{sha256} is not root's")));
    }
    if metadata.gid() != file_owner.1 {
        return Err(refuse(format!(
            "{sha256} is not grouped to the access group"
        )));
    }
    if metadata.mode() & 0o7777 != 0o640 {
        return Err(refuse(format!("{sha256} is not mode 0640")));
    }
    judge_entries(file.as_fd(), sha256, &refuse)?;
    if metadata.len() > PROMPT_READ_BOUND {
        return Err(refuse(format!(
            "{sha256} is {} bytes, past the bound of {PROMPT_READ_BOUND}",
            metadata.len()
        )));
    }
    // **Bounded through the read as well**, as a published save point is.
    let mut bytes = Vec::new();
    (&mut file)
        .take(PROMPT_READ_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| refuse(format!("{sha256} does not read: {e}")))?;
    if bytes.len() as u64 > PROMPT_READ_BOUND {
        return Err(refuse(format!(
            "{sha256} grew past the bound of {PROMPT_READ_BOUND} as it was read"
        )));
    }
    let digest: String = sha2::Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != sha256 {
        return Err(refuse(format!("{sha256} does not digest to its name")));
    }
    Ok(Kept::Held(bytes))
}

/// The temporary name `prompts/` is made and shaped under before its
/// rename, which a killed `install-state` may leave and the next one removes.
const PROMPTS_PARTIAL: &str = ".prompts.partial";

/// The temporary name a copy is written under before its rename, which a
/// killed `install-state` may leave and the next one removes under the lock.
const PARTIAL: &str = ".partial";

/// **`install-state`'s step 4, the copy laid**, per `weaver-admin-Spec`
/// section 4, under the invocation lock its caller holds: `prompts/` made
/// where it does not stand, under a temporary name given `file_owner`'s uid
/// and group and mode `0750` and then renamed into place, and judged; a
/// copy of `sha256` already standing judged by its bytes and kept;
/// otherwise the bytes written to a temporary file, given their owner,
/// group and `0640`, synced, renamed into place and the directory synced,
/// as `install-loop` lays the wire file; then the copy judged again by
/// [`read_kept`]. A failure refuses `BoundaryUnverified`, naming why on
/// standard error.
pub fn lay_copy(
    territory: BorrowedFd<'_>,
    file_owner: (u32, u32),
    sha256: &str,
    bytes: &[u8],
) -> Result<(), LifecycleRefusal> {
    use nix::fcntl::OFlag;
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt as _;
    let refuse = |why: String| {
        diag!("weaver-admin: the territory's {PROMPTS}/ {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    let directory_flags =
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    let directory = match nix::fcntl::openat(
        territory,
        PROMPTS,
        directory_flags,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(nix::errno::Errno::ENOENT) => {
            // **Made closed under a temporary name, shaped through its own
            // descriptor, then renamed into place**, so an `install-state` killed
            // midway leaves no `prompts/` of the wrong shape, only a
            // temporary one the next `install-state` removes.
            match nix::unistd::unlinkat(
                territory,
                PROMPTS_PARTIAL,
                nix::unistd::UnlinkatFlags::RemoveDir,
            ) {
                Ok(()) | Err(nix::errno::Errno::ENOENT) => {}
                Err(e) => {
                    return Err(refuse(format!(
                        "cannot be made: a stale {PROMPTS_PARTIAL} is not removed: {e}"
                    )));
                }
            }
            nix::sys::stat::mkdirat(
                territory,
                PROMPTS_PARTIAL,
                nix::sys::stat::Mode::from_bits_truncate(0o700),
            )
            .map_err(|e| refuse(format!("cannot be made: {e}")))?;
            let made = nix::fcntl::openat(
                territory,
                PROMPTS_PARTIAL,
                directory_flags,
                nix::sys::stat::Mode::empty(),
            )
            .map_err(|e| refuse(format!("does not open once made: {e}")))?;
            std::os::unix::fs::fchown(&made, Some(file_owner.0), Some(file_owner.1))
                .map_err(|e| refuse(format!("cannot be given its owner: {e}")))?;
            std::fs::File::from(
                made.try_clone()
                    .map_err(|e| refuse(format!("does not duplicate: {e}")))?,
            )
            .set_permissions(std::fs::Permissions::from_mode(0o750))
            .map_err(|e| refuse(format!("cannot be given its mode: {e}")))?;
            nix::fcntl::renameat(territory, PROMPTS_PARTIAL, territory, PROMPTS)
                .map_err(|e| refuse(format!("is not renamed into place: {e}")))?;
            nix::unistd::fsync(territory)
                .map_err(|e| refuse(format!("is not synced into the territory: {e}")))?;
            made
        }
        Err(e) => return Err(refuse(format!("does not open as a directory: {e}"))),
    };
    // **A copy of the same digest already standing is judged and kept**: its
    // name is its digest, so bytes that judge are these bytes. A name that
    // stands is no proof its entry survives a crash, as an earlier
    // `install-state` may have refused between its rename and its sync, so
    // `prompts/` and the territory are synced before the copy is taken as
    // laid.
    if let Kept::Held(_) = read_kept(territory, file_owner, sha256)? {
        nix::unistd::fsync(directory.as_fd()).map_err(|e| refuse(format!("is not synced: {e}")))?;
        nix::unistd::fsync(territory)
            .map_err(|e| refuse(format!("is not synced into the territory: {e}")))?;
        return Ok(());
    }
    match nix::unistd::unlinkat(
        directory.as_fd(),
        PARTIAL,
        nix::unistd::UnlinkatFlags::NoRemoveDir,
    ) {
        Ok(()) | Err(nix::errno::Errno::ENOENT) => {}
        Err(e) => {
            return Err(refuse(format!(
                "holds a stale {PARTIAL} that cannot be removed: {e}"
            )));
        }
    }
    let written = (|| -> std::io::Result<()> {
        let fd = nix::fcntl::openat(
            directory.as_fd(),
            PARTIAL,
            OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            nix::sys::stat::Mode::from_bits_truncate(0o600),
        )?;
        let mut file = std::fs::File::from(fd);
        file.write_all(bytes)?;
        std::os::unix::fs::fchown(&file, Some(file_owner.0), Some(file_owner.1))?;
        file.set_permissions(std::fs::Permissions::from_mode(0o640))?;
        file.sync_all()
    })();
    if let Err(e) = written {
        let _ = nix::unistd::unlinkat(
            directory.as_fd(),
            PARTIAL,
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        );
        return Err(refuse(format!("{PARTIAL} does not write: {e}")));
    }
    nix::fcntl::renameat(directory.as_fd(), PARTIAL, directory.as_fd(), sha256)
        .map_err(|e| refuse(format!("{PARTIAL} is not renamed to {sha256}: {e}")))?;
    nix::unistd::fsync(directory.as_fd()).map_err(|e| refuse(format!("is not synced: {e}")))?;
    nix::unistd::fsync(territory)
        .map_err(|e| refuse(format!("is not synced into the territory: {e}")))?;
    match read_kept(territory, file_owner, sha256)? {
        Kept::Held(_) => Ok(()),
        Kept::Unkept => Err(refuse(format!("{sha256} is not there once laid"))),
    }
}

/// **No access-control entry beyond the mode**, looked at on the descriptor
/// and failing closed, as `save-points/` and each published copy are judged.
fn judge_entries(
    fd: BorrowedFd<'_>,
    name: &str,
    refuse: &dyn Fn(String) -> LifecycleRefusal,
) -> Result<(), LifecycleRefusal> {
    let what = if name.is_empty() { "itself" } else { name };
    match crate::carries_access_entries_fd(fd) {
        Ok(false) => Ok(()),
        Ok(true) => Err(refuse(format!(
            "{what} carries an access-control entry beyond its mode"
        ))),
        Err(e) => Err(refuse(format!(
            "{what} does not say whether it carries an access-control entry: {e}"
        ))),
    }
}

#[cfg(test)]
mod tests;
