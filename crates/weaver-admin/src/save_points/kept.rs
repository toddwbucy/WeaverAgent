//! **The save points an agent keeps**, per `weaver-admin-Spec` section 4 (the
//! save points kept) and `weaver-admin-operator-contract` section 8.22, whose
//! state table is the authority: the file `save-points.kept`, the verb
//! `keep-save-points`, and the removal at the end of a clean unload.

use super::{
    MANIFEST, ManifestLine, Owner, SUFFIX, entry_stands, open_published, read_manifest,
    read_manifest_as_it_stands, sync_directory,
};
use crate::ServiceConfig;
use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::os::fd::{AsFd, BorrowedFd};
use weaver_types::kept::{KEEP_INPUT_BOUND, KEPT_FILE_BOUND, KeepAsk, Kept};
use weaver_types::{KeepInput, LifecycleAnswer, LifecycleRefusal};

/// The file's name beneath the territory.
pub(crate) const FILE: &str = "save-points.kept";
/// The temporary it is written to before its rename.
const PARTIAL: &str = "save-points.kept.partial";
/// The temporary the manifest is written to, in its own directory.
const MANIFEST_PARTIAL: &str = ".save-points.manifest.partial";

/// **`save-points.kept` read and judged** as `conversations` is: absent is
/// ten and no mark, and one that does not read refuses, so nothing is removed
/// under a mark that could not be read.
pub(crate) fn read(territory: BorrowedFd<'_>, access_gid: u32) -> Result<Kept, LifecycleRefusal> {
    let Some(bytes) = crate::schema_lay::read_owned(territory, FILE, access_gid, KEPT_FILE_BOUND)?
    else {
        return Ok(Kept::default());
    };
    Kept::read(&bytes).map_err(|why| {
        diag!("weaver-admin: the territory's {FILE} does not judge: {why}");
        LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(FILE.into())),
        }
    })
}

/// The file written by a temporary and a rename, as `conversations` is.
fn write(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    kept: &Kept,
) -> Result<(), LifecycleRefusal> {
    let refuse = |why: String| {
        diag!("weaver-admin: {FILE}: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    crate::schema_lay::write_partial(territory, PARTIAL, owner, &kept.spelled()).map_err(refuse)?;
    if let Err(e) = nix::fcntl::renameat(territory, PARTIAL, territory, FILE) {
        let _ = crate::schema_lay::remove_stale(territory, PARTIAL);
        return Err(refuse(format!("{PARTIAL} is not renamed: {e}")));
    }
    nix::unistd::fsync(territory).map_err(|e| {
        refuse(format!(
            "{FILE} is replaced, and the territory is not synced: {e}"
        ))
    })
}

/// `keep-save-points`' one line, read to its end within its bound.
fn read_input(input: impl std::io::Read) -> Result<KeepAsk, LifecycleRefusal> {
    let refused = |why: &str| {
        diag!("weaver-admin: keep-save-points: the standard input does not read: {why}");
        LifecycleRefusal::KeepRefused {
            cause: KeepInput::Input,
        }
    };
    let mut bytes = Vec::new();
    input
        .take(KEEP_INPUT_BOUND as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| refused(&e.to_string()))?;
    weaver_types::kept::read_ask(&bytes).map_err(refused)
}

/// **`keep-save-points`**: the number set, or one mark laid or lifted, under
/// the invocation lock, whether the agent runs or not. **Nothing is removed
/// here**: a smaller number, or a mark lifted, takes effect at the end of the
/// next clean unload.
pub(crate) fn keep(
    config: &ServiceConfig,
    owner: Owner,
    input: impl std::io::Read,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let ask = read_input(input)?;
    let _invocation = crate::start::take_invocation_lock(
        &config.run_directory(),
        crate::verb_table::HolderVerb::KeepSavePoints,
    )?;
    let territory = config.territory_fd()?;
    let held = read(territory, config.access_gid)?;
    // **A mark names a save point that a load could restore now**: one the
    // manifest lists and whose file is what its line says.
    if let KeepAsk::Mark(mark) = &ask
        && !stands(config, owner, &mark.save_point)?
    {
        return Ok(LifecycleAnswer::SavePointNotHere {
            save_point: mark.save_point.clone(),
        });
    }
    let Some(kept) = held.after(&ask) else {
        diag!(
            "weaver-admin: keep-save-points: {} marks stand already; lift one first",
            weaver_types::kept::MARKS_HELD
        );
        return Err(LifecycleRefusal::KeepRefused {
            cause: KeepInput::Count,
        });
    };
    if kept != held {
        write(territory, config.file_owner(), &kept)?;
    }
    Ok(LifecycleAnswer::SavePointsKept {
        keep: kept.keep,
        marks: kept.marks,
    })
}

/// Whether the manifest lists the digest and its file judges to it.
fn stands(config: &ServiceConfig, owner: Owner, digest: &str) -> Result<bool, LifecycleRefusal> {
    let directory = config.save_points_fd()?;
    let lines = read_manifest(directory, owner)?;
    let Some(line) = lines.iter().rfind(|line| line.digest == digest) else {
        return Ok(false);
    };
    match open_published(directory, line, config.file_owner()) {
        Ok(found) => Ok(found.is_some()),
        Err(why) => {
            diag!(
                "weaver-admin: the save point {} is not the file its line says ({why})",
                line.name
            );
            Ok(false)
        }
    }
}

/// The save point that a new line counts with: the one the run loaded and
/// then did nothing on, or the one that one counts with itself. **None where
/// no line names it**, so the new one counts for itself.
pub(super) fn counts_with(lines: &[ManifestLine], idle_since: Option<&str>) -> Option<String> {
    let loaded = idle_since?;
    let line = lines.iter().rfind(|line| line.digest == loaded)?;
    Some(line.idle_since.clone().unwrap_or(line.digest.clone()))
}

/// What the end of a clean unload removes: the published names, the oldest
/// first, and the lines the manifest keeps.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    remove: Vec<String>,
    lines: Vec<ManifestLine>,
}

/// **Which save points go** (Spec section 4, the save points kept). Counted
/// are the save points whose file stands and that no mark names; those that
/// hold what one before them held, but for the unload's own closing turn,
/// count with it as one, and with a marked one they are not counted, as it is
/// not. The newest `keep` of these stay, every file of each.
/// **The next load's never goes**: it is the newest, the number is at least
/// one, and a newest that is marked stays by its mark, as every marked one
/// does.
fn plan(lines: &[ManifestLine], kept: &Kept, stands: &dyn Fn(&str) -> bool) -> Plan {
    let mut newest: BTreeMap<&str, &ManifestLine> = BTreeMap::new();
    for line in lines {
        let entry = newest.entry(line.digest.as_str()).or_insert(line);
        if line.ordinal > entry.ordinal {
            *entry = line;
        }
    }
    let standing: Vec<&ManifestLine> = newest
        .values()
        .copied()
        .filter(|line| own_name(line) && stands(&line.name))
        .collect();
    // Each counted one by its newest ordinal.
    let mut counted: BTreeMap<&str, u64> = BTreeMap::new();
    let counts_as = |line: &'_ ManifestLine| -> String {
        line.idle_since.clone().unwrap_or(line.digest.clone())
    };
    let unmarked: Vec<(&ManifestLine, String)> = standing
        .iter()
        .filter(|line| !kept.marked(&line.digest))
        .map(|line| (*line, counts_as(line)))
        .filter(|(_, root)| !kept.marked(root))
        .collect();
    for (line, root) in &unmarked {
        let highest = counted.entry(root.as_str()).or_insert(line.ordinal);
        *highest = (*highest).max(line.ordinal);
    }
    let mut ranked: Vec<(&str, u64)> = counted.into_iter().collect();
    ranked.sort_by_key(|(_, ordinal)| std::cmp::Reverse(*ordinal));
    let stay: std::collections::BTreeSet<&str> = ranked
        .iter()
        .take(usize::try_from(kept.keep).unwrap_or(usize::MAX))
        .map(|(root, _)| *root)
        .collect();
    let mut remove: Vec<&ManifestLine> = unmarked
        .iter()
        .filter(|(_, root)| !stay.contains(root.as_str()))
        .map(|(line, _)| *line)
        .collect();
    remove.sort_by_key(|line| line.ordinal);
    // **A line goes with its file**: those removed here, and those a removal
    // cut short left behind, which are older than every counted one that
    // stays. Any other line whose file is gone stays in the list, which says
    // so.
    let oldest = unmarked
        .iter()
        .filter(|(line, _)| !remove.iter().any(|gone| gone.digest == line.digest))
        .map(|(line, _)| line.ordinal)
        .min();
    let kept_line = |line: &&ManifestLine| {
        let digest = line.digest.as_str();
        if kept.marked(digest) {
            return true;
        }
        if remove.iter().any(|gone| gone.digest == digest) {
            return false;
        }
        let of = newest[digest];
        !own_name(of) || stands(&of.name) || oldest.is_none_or(|oldest| of.ordinal > oldest)
    };
    Plan {
        remove: remove.iter().map(|line| line.name.clone()).collect(),
        lines: lines.iter().filter(kept_line).cloned().collect(),
    }
}

/// Whether a line's name is a published name of its own digest, so that no
/// line can have another entry unlinked.
fn own_name(line: &ManifestLine) -> bool {
    !line.name.contains('/') && line.name.ends_with(&format!("-{}{SUFFIX}", line.digest))
}

/// **The removal at the end of a clean unload** (Spec section 4), the
/// invocation lock the caller's, the run gone, its save point published and
/// its marker closed. `said` takes one line for each file removed, and one
/// for what stopped the removal.
///
/// **The files go first, the oldest first, and the manifest's lines after
/// them**: a stop between the two leaves lines whose files are gone, which the
/// list names as such, no load selects, and the next clean unload drops. The
/// manifest is replaced by a rename, so a reader sees the old one or the new.
pub(crate) fn remove_past_the_newest(
    directory: BorrowedFd<'_>,
    owner: Owner,
    kept: &Kept,
    said: &mut dyn FnMut(&str),
) {
    let standing = match read_manifest_as_it_stands(directory, owner) {
        Ok(standing) => standing,
        Err(_) => return said("no save point is removed: the manifest does not read"),
    };
    let lines: Vec<ManifestLine> = standing.iter().map(|(line, _)| line.clone()).collect();
    let plan = plan(&lines, kept, &|name| entry_stands(directory, name));
    for name in &plan.remove {
        match nix::unistd::unlinkat(
            directory,
            name.as_str(),
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        ) {
            Ok(()) => said(&format!(
                "removed the save point {name}, older than the newest {}",
                kept.keep
            )),
            // The lines stay whole, so the next clean unload begins again.
            Err(e) => {
                return said(&format!(
                    "the save point {name} is not removed ({e}); it and what else is past the newest {} wait for the next unload",
                    kept.keep
                ));
            }
        }
    }
    if plan.lines.len() == lines.len() {
        return;
    }
    // The lines that stay are some of those that stood, in their order.
    let mut stay = plan.lines.iter().peekable();
    let texts: Vec<String> = standing
        .into_iter()
        .filter(|(line, _)| stay.next_if_eq(&line).is_some())
        .map(|(_, text)| text)
        .collect();
    if let Err(why) =
        sync_directory(directory).and_then(|()| replace_manifest(directory, owner, &texts))
    {
        said(&format!(
            "the manifest still lists the save points removed ({why}); the next unload drops their lines"
        ));
    }
}

/// The manifest replaced whole by lines as they stood, root's and mode `0644`
/// as an append leaves it.
fn replace_manifest(
    directory: BorrowedFd<'_>,
    owner: Owner,
    lines: &[String],
) -> std::io::Result<()> {
    let unlink = || {
        nix::unistd::unlinkat(
            directory,
            MANIFEST_PARTIAL,
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        )
    };
    let _ = unlink();
    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::from(nix::fcntl::openat(
            directory,
            MANIFEST_PARTIAL,
            nix::fcntl::OFlag::O_WRONLY
                | nix::fcntl::OFlag::O_CREAT
                | nix::fcntl::OFlag::O_EXCL
                | nix::fcntl::OFlag::O_NOFOLLOW
                | nix::fcntl::OFlag::O_CLOEXEC,
            nix::sys::stat::Mode::from_bits_truncate(0o644),
        )?);
        nix::unistd::fchown(
            file.as_fd(),
            Some(nix::unistd::Uid::from_raw(owner.uid)),
            Some(nix::unistd::Gid::from_raw(owner.gid)),
        )?;
        nix::sys::stat::fchmod(
            file.as_fd(),
            nix::sys::stat::Mode::from_bits_truncate(0o644),
        )?;
        for line in lines {
            file.write_all(line.as_bytes())?;
            file.write_all(b"\n")?;
        }
        file.sync_all()?;
        nix::fcntl::renameat(directory, MANIFEST_PARTIAL, directory, MANIFEST)?;
        Ok(())
    })();
    if written.is_err() {
        let _ = unlink();
    }
    written?;
    sync_directory(directory)
}

#[cfg(test)]
mod tests;
