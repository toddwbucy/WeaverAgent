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
fn schema_input(cause: weaver_types::LoopInput) -> SchemaInput {
    match cause {
        weaver_types::LoopInput::Frame => SchemaInput::Frame,
        weaver_types::LoopInput::Digest => SchemaInput::Digest,
        weaver_types::LoopInput::Encoding => SchemaInput::Encoding,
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
    let refuse = |what: &str| {
        diag!("weaver-admin: the territory's {SCHEMA_FILE} {what}");
        LifecycleRefusal::BoundaryUnverified
    };
    let fd = match nix::fcntl::openat(
        territory,
        SCHEMA_FILE,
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
        .take(weaver_types::SCHEMA_FILE_BOUND as u64 + 1)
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
fn remove_stale(territory: BorrowedFd<'_>, name: &str) -> Result<(), String> {
    match nix::unistd::unlinkat(territory, name, nix::unistd::UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(nix::errno::Errno::ENOENT) => Ok(()),
        Err(e) => Err(format!("a stale {name} is not removed: {e}")),
    }
}

/// **A temporary made beneath the territory with `O_EXCL`**, set through its
/// descriptor to `owner` and mode `0640`, written and synced. A failure
/// removes it.
fn write_partial(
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
    if let Some(index) = query_hiding_origin(&parsed) {
        diag!(
            "weaver-admin: lay-schema: the named query {} reads a table a named append names and selects no origin column",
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

/// **A named query that reads a table some named append names selects that
/// table's `origin`** (`state-management-spec-15` VB-APPEND,
/// `weaver-admin-Spec` section 4): answers the place of the first query that
/// does not. Admin links no engine and parses no SQL, so this is a reading of
/// the statement's text: a table it names in a `FROM` list or after a
/// `JOIN`, and no select list holding `origin`, `*` or `t.*`. The member's
/// proof at open is the exact judgment and the backstop
/// (`weaver-state-Spec` section 3), so where this reading admits a statement
/// the member refuses, the first load refuses it.
fn query_hiding_origin(schema: &weaver_types::SchemaFile) -> Option<usize> {
    let appended: Vec<String> = schema
        .append
        .iter()
        .map(|append| append.table.to_ascii_lowercase())
        .collect();
    if appended.is_empty() {
        return None;
    }
    schema.query.iter().position(|query| {
        let tokens = sql_tokens(&query.sql);
        reads_any(&tokens, &appended) && !selects_origin(&tokens)
    })
}

/// The statement's words, lowercased, with quoted identifiers unquoted,
/// string literals and comments dropped, and the punctuation the reading
/// needs kept as tokens of their own.
fn sql_tokens(sql: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut word = c.to_ascii_lowercase().to_string();
                while let Some(&next) = chars.peek() {
                    if !(next.is_ascii_alphanumeric() || next == '_') {
                        break;
                    }
                    word.push(next.to_ascii_lowercase());
                    chars.next();
                }
                tokens.push(word);
            }
            '"' | '`' | '[' => {
                let close = if c == '[' { ']' } else { c };
                let word: String = chars.by_ref().take_while(|&next| next != close).collect();
                tokens.push(word.to_ascii_lowercase());
            }
            '\'' => {
                chars
                    .by_ref()
                    .take_while(|&next| next != '\'')
                    .for_each(drop);
            }
            '-' if chars.peek() == Some(&'-') => {
                chars
                    .by_ref()
                    .take_while(|&next| next != '\n')
                    .for_each(drop);
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = ' ';
                for next in chars.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            '(' | ')' | ',' | '*' | '.' => tokens.push(c.to_string()),
            _ => {}
        }
    }
    tokens
}

/// The words that end a `FROM` list.
const FROM_ENDS: [&str; 21] = [
    "where",
    "group",
    "order",
    "limit",
    "having",
    "window",
    "union",
    "intersect",
    "except",
    "join",
    "on",
    "using",
    "inner",
    "left",
    "right",
    "cross",
    "natural",
    "full",
    "outer",
    ")",
    "(",
];

/// Whether the statement names one of `tables` in a `FROM` list or after a
/// `JOIN`.
fn reads_any(tokens: &[String], tables: &[String]) -> bool {
    let named = |token: &String| tables.contains(token);
    tokens
        .iter()
        .enumerate()
        .any(|(index, token)| match token.as_str() {
            // The joined table is the next word, or the one after `schema.`.
            "join" => {
                let at = if tokens.get(index + 2).map(String::as_str) == Some(".") {
                    index + 3
                } else {
                    index + 1
                };
                tokens.get(at).is_some_and(named)
            }
            "from" => tokens[index + 1..]
                .iter()
                .take_while(|next| !FROM_ENDS.contains(&next.as_str()))
                .any(named),
            _ => false,
        })
}

/// Whether a select list holds `origin`, or a star standing as an item
/// (`*`, `t.*`), which selects every column the origin among them.
fn selects_origin(tokens: &[String]) -> bool {
    tokens.iter().enumerate().any(|(start, token)| {
        if token != "select" {
            return false;
        }
        let mut depth = 0usize;
        for (index, next) in tokens.iter().enumerate().skip(start + 1) {
            match next.as_str() {
                "(" => depth += 1,
                ")" if depth == 0 => break,
                ")" => depth -= 1,
                "from" if depth == 0 => break,
                "origin" => return true,
                "*" if matches!(
                    tokens[index - 1].as_str(),
                    "select" | "," | "." | "distinct" | "all"
                ) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    })
}

#[cfg(test)]
mod tests;
