//! **`lay-schema`, the agent's schema laid once**, per `weaver-admin-Spec`
//! section 4 (the schema, laid), on the operator's rulings of 2026-12-11: the
//! frame judged before any lock, both locks taken, the declaration and the
//! bytes judged by the parse alone, what stands read, then the file laid with
//! `RENAME_NOREPLACE` and the declaration's `[state-schema]` appended, each
//! where what stands asks for it, both judged again by the inventory's own
//! judge, and `SchemaLaid`. **This crate is the one writer of both**, so the
//! key and the laid bytes cannot disagree: admin writes both, or refuses.
//!
//! [`judge_schema`] is the inventory's judgment of the laid file
//! (`weaver-admin-Spec` section 4, the inventory), which the lay's step 7
//! runs as the inventory will.

use std::io::{Read as _, Write as _};
use std::os::fd::{AsFd as _, BorrowedFd};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

use nix::fcntl::OFlag;
use weaver_types::{FieldName, LifecycleAnswer, LifecycleRefusal, SchemaInput, StateSchema};

use crate::log::SchemaLogged;
use crate::{ServiceConfig, loop_folder};
use query_origin::{query_hiding_origin, query_reading_hidden};

/// The laid schema file's name in the territory.
pub(crate) const SCHEMA_FILE: &str = "schema.toml";

/// The temporary the file is written under before its rename, which a killed
/// lay may leave and the next one removes under the locks.
const SCHEMA_PARTIAL: &str = ".schema.toml.partial";

/// The temporary the declaration with its key is written under.
const DECLARATION_PARTIAL: &str = ".agent.toml.partial";

/// The declaration's file in the territory.
const DECLARATION: &str = "agent.toml";

/// The refusal that names the binding of the schema.
fn state_schema_invalid() -> LifecycleRefusal {
    LifecycleRefusal::ConfigInvalid {
        field: Some(FieldName("state-schema".into())),
    }
}

/// The frame's causes as `lay-schema` names them.
fn schema_input(cause: crate::loop_folder::FrameFault) -> SchemaInput {
    match cause {
        crate::loop_folder::FrameFault::Frame => SchemaInput::Frame,
        crate::loop_folder::FrameFault::Digest => SchemaInput::Digest,
        crate::loop_folder::FrameFault::Encoding => SchemaInput::Encoding,
    }
}

/// **The laid file, opened beneath the territory's descriptor and judged on
/// that descriptor as `agent.toml` is** (`weaver-admin-Spec` section 9):
/// opened without following a link and without blocking, a regular file of
/// one link,
/// root's, grouped to the access group, mode `0640` exactly and carrying no
/// access entry beyond its mode, then read through that descriptor alone, at
/// most one byte past the schema file's bound. `None` where no file stands. A
/// file that stands and does not judge refuses `BoundaryUnverified`, naming
/// why on standard error, and is never read as no file.
pub(crate) fn read_laid(
    territory: BorrowedFd<'_>,
    access_gid: u32,
) -> Result<Option<Vec<u8>>, LifecycleRefusal> {
    read_owned(
        territory,
        SCHEMA_FILE,
        access_gid,
        weaver_types::SCHEMA_FILE_BOUND as u64,
    )
}

/// **A root-owned file of the territory, read as [`read_laid`] reads the
/// schema**: `name` absent answers `None`; otherwise a regular file of one
/// link, root's, grouped to the access group, mode `0640` and carrying no
/// access-control entry, each failure refusing `BoundaryUnverified` said on
/// standard error. At most `bound` bytes and one past are read, so a caller
/// tells a file past its bound by the length.
pub(crate) fn read_owned(
    territory: BorrowedFd<'_>,
    name: &str,
    access_gid: u32,
    bound: u64,
) -> Result<Option<Vec<u8>>, LifecycleRefusal> {
    let refuse = |what: &str| {
        diag!("weaver-admin: the territory's {name} {what}");
        LifecycleRefusal::BoundaryUnverified
    };
    let fd = match nix::fcntl::openat(
        territory,
        name,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(nix::errno::Errno::ENOENT) => return Ok(None),
        Err(nix::errno::Errno::ELOOP) => return Err(refuse("is a link")),
        Err(_) => return Err(refuse("does not open")),
    };
    let file = std::fs::File::from(fd);
    let metadata = file.metadata().map_err(|_| refuse("does not stat"))?;
    if !metadata.is_file() {
        return Err(refuse("is not a regular file"));
    }
    // **Of one link** (Spec section 9), as the loop folder's files are: a
    // second name would let the bytes change through it.
    if metadata.nlink() != 1 {
        return Err(refuse("is not of one link"));
    }
    if metadata.uid() != nix::unistd::geteuid().as_raw() {
        return Err(refuse("is not root's"));
    }
    if metadata.gid() != access_gid {
        return Err(refuse("is not grouped to the access group"));
    }
    if metadata.mode() & 0o7777 != 0o640 {
        return Err(refuse(
            "is not mode 0640, root's and read by the access group alone",
        ));
    }
    match crate::carries_access_entries_fd(file.as_fd()) {
        Ok(false) => {}
        Ok(true) => return Err(refuse("carries an access-control entry beyond its mode")),
        Err(_) => {
            return Err(refuse(
                "does not say whether it carries an access-control entry",
            ));
        }
    }
    let mut bytes = Vec::new();
    (&file)
        .take(bound + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| refuse("does not read"))?;
    Ok(Some(bytes))
}

/// **The inventory's judgment of the schema**, per `weaver-admin-Spec`
/// section 4 (the inventory), for a serving or `Seeding` binding: the
/// declaration names a schema, a file stands beneath the territory and judges
/// ([`read_laid`]), its bytes' sha256 is `[state-schema].sha256`, and the
/// floor's grammar takes them. Each failure but the file's own judgment
/// refuses `ConfigInvalid` naming `state-schema`, so a schema not laid, or
/// another than the one declared, never stands a member. Answers the bytes as
/// read, which the enter will carry, and their parse.
pub(crate) fn judge_schema(
    territory: BorrowedFd<'_>,
    access_gid: u32,
    declared: Option<&StateSchema>,
) -> Result<(Vec<u8>, weaver_types::SchemaFile), LifecycleRefusal> {
    let Some(declared) = declared else {
        diag!("weaver-admin: the declaration names no schema; lay one with lay-schema");
        return Err(state_schema_invalid());
    };
    let Some(bytes) = read_laid(territory, access_gid)? else {
        diag!("weaver-admin: the declared schema is not laid: no {SCHEMA_FILE} stands");
        return Err(state_schema_invalid());
    };
    let digest = loop_folder::hex_digest(&bytes);
    if digest != declared.sha256 {
        diag!(
            "weaver-admin: the laid {SCHEMA_FILE} is {digest}, not the declared {}",
            declared.sha256
        );
        return Err(state_schema_invalid());
    }
    match weaver_types::parse_schema(&bytes) {
        Ok(file) => Ok((bytes, file)),
        Err(error) => {
            diag!("weaver-admin: the laid {SCHEMA_FILE} does not parse: {error:?}");
            Err(state_schema_invalid())
        }
    }
}

/// **What a lay writes, from what stands** (step 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writes {
    /// Nothing laid and no schema named: the file, then the key.
    Both,
    /// The file stands with these bytes and no schema is named, a lay stopped
    /// between its two writes: the key alone.
    Key,
    /// Both stand with these values: nothing.
    Neither,
}

/// **Step 4's four cases**: `laid` the bytes standing, `named` the
/// declaration's key. Any case but the three [`Writes`] names refuses
/// `laid`, since a changed schema is a new agent and nothing is replaced.
fn writes(
    laid: Option<&[u8]>,
    named: Option<&StateSchema>,
    frame: &StateSchema,
) -> Result<Writes, LifecycleRefusal> {
    let same_bytes = laid.map(loop_folder::hex_digest).as_deref() == Some(frame.sha256.as_str());
    match (laid, named) {
        (None, None) => Ok(Writes::Both),
        (Some(_), None) if same_bytes => Ok(Writes::Key),
        (Some(_), Some(named)) if same_bytes && named == frame => Ok(Writes::Neither),
        _ => Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Laid,
            field: None,
        }),
    }
}

/// The key's table as the lay appends it: `[state-schema]`, then `sha256`,
/// `version` and `origin` one to a line, `origin` a TOML basic string with
/// each `"` and `\` escaped, which is all `origin`'s rule leaves to escape.
fn key_table(frame: &StateSchema) -> String {
    let origin = frame.origin.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "[state-schema]\nsha256 = \"{}\"\nversion = {}\norigin = \"{origin}\"\n",
        frame.sha256, frame.version
    )
}

/// The declaration with its key appended: the bytes as the parse read them,
/// a line feed where they do not end in one, then the table.
fn with_key(source: &str, frame: &StateSchema) -> String {
    let mut declaration = source.to_string();
    if !declaration.is_empty() && !declaration.ends_with('\n') {
        declaration.push('\n');
    }
    declaration.push_str(&key_table(frame));
    declaration
}

/// A stale temporary a killed lay left, removed under the locks.
pub(crate) fn remove_stale(territory: BorrowedFd<'_>, name: &str) -> Result<(), String> {
    match nix::unistd::unlinkat(territory, name, nix::unistd::UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(nix::errno::Errno::ENOENT) => Ok(()),
        Err(e) => Err(format!("a stale {name} is not removed: {e}")),
    }
}

/// **A temporary made beneath the territory with `O_EXCL`**, set through its
/// descriptor to `owner` and mode `0640`, written and synced. A failure
/// removes it.
pub(crate) fn write_partial(
    territory: BorrowedFd<'_>,
    name: &str,
    owner: (u32, u32),
    bytes: &[u8],
) -> Result<(), String> {
    remove_stale(territory, name)?;
    let written = (|| -> std::io::Result<()> {
        let fd = nix::fcntl::openat(
            territory,
            name,
            OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            nix::sys::stat::Mode::from_bits_truncate(0o600),
        )?;
        let mut file = std::fs::File::from(fd);
        std::os::unix::fs::fchown(&file, Some(owner.0), Some(owner.1))?;
        file.set_permissions(std::fs::Permissions::from_mode(0o640))?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    written.map_err(|e| {
        let _ = nix::unistd::unlinkat(territory, name, nix::unistd::UnlinkatFlags::NoRemoveDir);
        format!("{name} does not write: {e}")
    })
}

/// **Step 5, the file laid once and never replaced**: the temporary written,
/// then renamed into place with `RENAME_NOREPLACE`, so a lay never replaces
/// a file whatever stands at the name, and the territory synced. A file that
/// appeared at the name refuses `laid`, the temporary removed.
fn lay_file(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    bytes: &[u8],
) -> Result<(), LifecycleRefusal> {
    let refuse = |why: String| {
        diag!("weaver-admin: lay-schema: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    write_partial(territory, SCHEMA_PARTIAL, owner, bytes).map_err(refuse)?;
    match nix::fcntl::renameat2(
        territory,
        SCHEMA_PARTIAL,
        territory,
        SCHEMA_FILE,
        nix::fcntl::RenameFlags::RENAME_NOREPLACE,
    ) {
        Ok(()) => {}
        Err(e) => {
            let _ = remove_stale(territory, SCHEMA_PARTIAL);
            if e == nix::errno::Errno::EEXIST {
                diag!("weaver-admin: lay-schema: a {SCHEMA_FILE} appeared under the locks");
                return Err(LifecycleRefusal::SchemaRefused {
                    cause: SchemaInput::Laid,
                    field: None,
                });
            }
            return Err(refuse(format!("{SCHEMA_PARTIAL} is not renamed: {e}")));
        }
    }
    Ok(())
}

/// **The territory synced after a rename**, its own step so the caller
/// records what the rename put in place before a failed sync refuses: the
/// file or the key stands once renamed, whether or not the sync answers.
fn sync_territory(territory: BorrowedFd<'_>) -> Result<(), LifecycleRefusal> {
    nix::unistd::fsync(territory).map_err(|e| {
        diag!("weaver-admin: lay-schema: the territory is not synced: {e}");
        LifecycleRefusal::BoundaryUnverified
    })
}

/// **Step 6, the key written into the declaration, whole**: the temporary
/// holds the declaration as the parse read it with the table appended, is
/// parsed again and its `[state-schema]` compared with the frame's, so a
/// declaration a load would not read is never put in place, then synced.
/// Directly before the rename `agent.toml` is read again and compared byte
/// for byte with what the parse read, so an operator's edit while the lay held
/// its locks refuses `laid`, never lost under the appended key.
fn write_key(
    config: &ServiceConfig,
    territory: BorrowedFd<'_>,
    source: &str,
    frame: &StateSchema,
) -> Result<(), LifecycleRefusal> {
    let refuse = |why: String| {
        diag!("weaver-admin: lay-schema: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    let declaration = with_key(source, frame);
    let parsed = crate::inventory::parse_declaration(&declaration)?;
    if parsed.state_schema.as_ref() != Some(frame) {
        diag!(
            "weaver-admin: lay-schema: the declaration with its key does not read back the frame's"
        );
        return Err(state_schema_invalid());
    }
    write_partial(
        territory,
        DECLARATION_PARTIAL,
        config.file_owner(),
        declaration.as_bytes(),
    )
    .map_err(refuse)?;
    let unchanged = crate::read_declaration_bytes(config)
        .map(|now| now == source.as_bytes())
        .unwrap_or(false);
    if !unchanged {
        let _ = remove_stale(territory, DECLARATION_PARTIAL);
        diag!(
            "weaver-admin: lay-schema: agent.toml changed while the lay held its locks; the declaration is not renamed, {SCHEMA_FILE} stands with the frame's bytes, and the same lay asked again reads the edit and completes it"
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    }
    if let Err(e) = nix::fcntl::renameat(territory, DECLARATION_PARTIAL, territory, DECLARATION) {
        let _ = remove_stale(territory, DECLARATION_PARTIAL);
        return Err(refuse(format!("{DECLARATION_PARTIAL} is not renamed: {e}")));
    }
    Ok(())
}

/// **`lay-schema`**, per `weaver-admin-Spec` section 4 (the schema, laid),
/// steps 1 to 8. `laid` and `wrote` are set once the frame is judged, for the
/// outcome's `admin.log` line, `wrote` naming what was written as it is.
pub(crate) fn lay(
    config: &ServiceConfig,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
    wrote: &mut Option<SchemaLogged>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    // Step 1: the input, before any lock.
    let (
        frame_read,
        loop_folder::SchemaFrameSaid {
            version,
            origin,
            routes_required,
        },
    ) = loop_folder::read_schema_frame(input).map_err(|cause| LifecycleRefusal::SchemaRefused {
        cause: schema_input(cause),
        field: None,
    })?;
    let bytes = frame_read.bytes.len() as u64;
    let frame = StateSchema {
        sha256: frame_read.sha256.clone(),
        version,
        origin,
    };
    *wrote = Some(SchemaLogged {
        version: frame.version,
        origin: frame.origin.clone(),
        wrote: "neither",
    });
    // Step 2: the invocation lock, then the run lock, both held to the end.
    let run_directory = config.run_directory();
    let _invocation = crate::start::take_invocation_lock(
        &run_directory,
        crate::verb_table::HolderVerb::LaySchema,
    )?;
    let Some(_run) = crate::start::take_run_lock(&run_directory)? else {
        return Err(LifecycleRefusal::AgentRunning);
    };
    crate::require_unloaded(config)?;
    // Step 3: the declaration and the bytes, by the parse alone.
    let territory = config.territory_fd()?;
    let source = crate::read_declaration(config)?;
    let declaration = crate::inventory::parse_declaration(&source)?;
    if matches!(
        declaration.binding_kind,
        Some(weaver_types::BindingKind::Diagnostic)
    ) {
        diag!("weaver-admin: lay-schema: a diagnostic binding stands no declared table");
        return Err(state_schema_invalid());
    }
    let parsed = match weaver_types::parse_schema(&frame_read.bytes) {
        Ok(parsed) => parsed,
        Err(error) => {
            diag!("weaver-admin: lay-schema: the schema grammar refuses the bytes: {error:?}");
            return Err(LifecycleRefusal::SchemaRefused {
                cause: SchemaInput::Grammar,
                field: error.field,
            });
        }
    };
    // **A frame that asks for `routes` refuses a schema that declares none**
    // (`state-management-spec-15` VB-ROUTE, `weaver-admin-operator-contract`
    // section 8.16, the planning seat's answer of 2026-12-17): the service
    // asks so on a version 9 connection, where the gate admits only by a
    // route, so an agent laid without the table could admit no one. A frame
    // that does not ask lays as version 8 does. The grammar reads either
    // file, so the refusal is the laying's (`weaver-types-Spec` section 2.1).
    if routes_required && !parsed.declares_routes() {
        diag!("weaver-admin: lay-schema: the frame asks for routes and the schema declares none");
        return Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Routes,
            field: None,
        });
    }
    if let Some(index) = query_reading_hidden(&parsed) {
        diag!(
            "weaver-admin: lay-schema: the named query {} reads a table whose access is hidden",
            weaver_types::write_grammar::quoted(&parsed.query[index].name)
        );
        return Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Grammar,
            field: Some(FieldName(format!("query.{index}"))),
        });
    }
    if let Some(index) = query_hiding_origin(&parsed) {
        diag!(
            "weaver-admin: lay-schema: the named query {} reads a table a named append, a prepared write or a rule names and selects no origin column",
            weaver_types::write_grammar::quoted(&parsed.query[index].name)
        );
        return Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Grammar,
            field: Some(FieldName(format!("query.{index}"))),
        });
    }
    // Step 4: what stands decides what is written.
    let standing = read_laid(territory, config.access_gid)?;
    let writes = writes(
        standing.as_deref(),
        declaration.state_schema.as_ref(),
        &frame,
    )
    .inspect_err(|_| {
        diag!(
            "weaver-admin: lay-schema: another schema is laid or named; a changed schema is a new agent, and nothing is replaced"
        );
    })?;
    // **`laid` names only bytes laid or found laid** (Spec section 8): the
    // file stands with the frame's bytes where no file is written, and once
    // step 5 has laid it where one is, so a refusal before either leaves the
    // outcome's line naming none.
    let found = || Some((frame.sha256.clone(), bytes));
    if writes != Writes::Both {
        *laid = found();
    }
    let mut record = |what: &'static str| {
        if let Some(logged) = wrote.as_mut() {
            logged.wrote = what;
        }
    };
    // Steps 5 and 6.
    // Each rename is recorded before the territory's sync, so a sync that
    // fails refuses with the line naming what stands.
    if writes == Writes::Both {
        lay_file(territory, config.file_owner(), &frame_read.bytes)?;
        *laid = found();
        record("file");
        sync_territory(territory)?;
    }
    if writes != Writes::Neither {
        write_key(config, territory, &source, &frame)?;
        record(if writes == Writes::Both {
            "both"
        } else {
            "key"
        });
        sync_territory(territory)?;
    }
    // Step 7: both judged again, by the inventory's own judge, the
    // declaration read again from the territory.
    let reread = crate::read_declaration_bytes(config)?;
    let source = std::str::from_utf8(&reread).map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    let declaration = crate::inventory::parse_declaration(source)?;
    judge_schema(
        territory,
        config.access_gid,
        declaration.state_schema.as_ref(),
    )?;
    if declaration.state_schema.as_ref() != Some(&frame) {
        diag!(
            "weaver-admin: lay-schema: the declaration does not name the frame's schema once laid"
        );
        return Err(state_schema_invalid());
    }
    // Step 8: the answer.
    Ok(LifecycleAnswer::SchemaLaid {
        sha256: frame.sha256,
        bytes,
        version: frame.version,
        origin: frame.origin,
        again: writes == Writes::Neither,
    })
}

mod query_origin;

#[cfg(test)]
mod tests;
