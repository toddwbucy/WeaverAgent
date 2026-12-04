//! **The kept copies of the prompts `seed` entered**, `prompts/` in the
//! territory, and **`read-prompt`**, which reads back the prompt the published
//! manifest makes the next load seat, per `weaver-admin-Spec` sections 4 and 9.
//!
//! `prompts/` is `root:weaver-<agent>-admin 0750` and each copy in it,
//! `prompts/<sha256>`, is `0640`, judged as `save-points/` and a published save
//! point are. This crate alone writes it (`seed`, act 5 C3) and reads it
//! (`read-prompt`). A read takes no lock and writes nothing.

use std::io::Read as _;
use std::os::fd::{AsFd, BorrowedFd};

use sha2::Digest as _;
use weaver_types::{LifecycleAnswer, LifecycleRefusal};

use crate::save_points::{self, LinePrompt, Owner};

/// The territory's entry holding the kept copies.
pub const PROMPTS: &str = "prompts";

/// **A prompt's bytes**: at most 262144, the bound `seed`'s frame admits
/// (`weaver-admin-Spec` section 4), so no copy this crate laid is past it.
pub const PROMPT_BOUND: u64 = 262_144;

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
/// access-control entry, within [`PROMPT_BOUND`], and its bytes digesting to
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
    if metadata.len() > PROMPT_BOUND {
        return Err(refuse(format!(
            "{sha256} is {} bytes, past the bound of {PROMPT_BOUND}",
            metadata.len()
        )));
    }
    // **Bounded through the read as well**, as a published save point is.
    let mut bytes = Vec::new();
    (&mut file)
        .take(PROMPT_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| refuse(format!("{sha256} does not read: {e}")))?;
    if bytes.len() as u64 > PROMPT_BOUND {
        return Err(refuse(format!(
            "{sha256} grew past the bound of {PROMPT_BOUND} as it was read"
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
