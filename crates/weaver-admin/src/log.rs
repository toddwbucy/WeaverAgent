//! conforms: admin-log-ndjson-own-schema
//! conforms: admin-log-never-records-agent-conduct
//! conforms: admin-rollback-logs-its-account
//!
//! The operations log, per `weaver-admin-Spec` section 8: NDJSON, one act per
//! line, sharing no schema with the trace.
//!
//! **What is logged is supervision and never conduct.** Transitions directed
//! and their outcomes, refusals issued, rollbacks with what each act undid or
//! could not, and units started and stopped. Never a fact about what an agent
//! did: the moment a line describes conduct rather than supervision it is a
//! second record of the agent, and conduct is recorded in the trace the
//! harness authors. The instrument is review, no mechanism being able to tell
//! a line about supervision from a line about conduct.

use std::io::Write;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::Path;

/// One supervisory act, per `weaver-admin-Spec` section 8: the command line,
/// the caller's uid, what was asked, and the outcome, the wall time added at the write. The field set is this
/// crate's own and deliberately not the event envelope, because a shared
/// schema is how a second author drifts into the first's record.
#[derive(Debug, Clone)]
pub struct Act {
    pub verb: &'static str,
    pub agent: String,
    /// The command line as the rule grants it, `weaver-admin <verb> <agent>`.
    pub command: String,
    /// The uid sudo reported, or 0 at a root shell.
    pub uid: u32,
    pub outcome: String,
    /// For a load's line: the agent's SPU path, per sections 8 and 9, which
    /// SPU admin handed the worker being supervision.
    pub spu: Option<String>,
    /// For an install's line from its replace on: the sha256 and the byte
    /// count laid, a refusal at the second judge included, per Spec section 4.
    /// For a `gate-adopt`'s line from its rename on: the config's.
    pub laid: Option<(String, u64)>,
    /// For a state-form `install-state`'s line from its copy on: the entries'
    /// count and digest, per Spec section 4, step 7.
    pub entries: Option<weaver_types::SeedEntries>,
    /// What failed after a commit and refused nothing, per Spec section 4:
    /// a `gate-adopt`'s unsynced folder, or its kept request left standing.
    pub after: Vec<String>,
    /// For a `lay-schema`'s line once its frame is judged: the frame's
    /// `version` and `origin` and which of the file and the key it wrote, per
    /// Spec section 4, the schema, laid. The sha256 and the byte count are
    /// `laid`'s.
    pub schema: Option<SchemaLogged>,
    /// **For an act's final line, whether it emptied `conversations`**
    /// (`weaver-admin-Spec` section 4, a channel's conversation):
    /// `install-state`, `install-tables` and `restore` name it once emptied,
    /// spelled `"conversations":"emptied"`.
    pub emptied: bool,
    /// **For a held turn's answer, the run and the turn it named**
    /// (`weaver-admin-operator-contract` section 8.17, the record), each a
    /// JSON string, spelled `"run"` and `"turn"`; `None` where the line did
    /// not read.
    pub held: Option<(String, String)>,
    /// **For `set-conversation`, the channel and the conversation its line
    /// asked for** (section 8.19, the record), spelled `"channel"` and
    /// `"conversation"`, a clear's `null`; `None` where the line did not read.
    /// They name the request as read, on a refusal too (a channel past the
    /// count, an unconcluded install), so a reader checks the line's
    /// `outcome` for whether the setting was kept.
    pub setting: Option<(u64, Option<String>)>,
    /// **For `install-loop` and `read-loop`, the loop named** (Spec section
    /// 4, several loops, by name), spelled `"loop"`, and for an install its
    /// cap, `"max_decodes"`; `None` where the input did not read.
    pub named: Option<(String, Option<u8>)>,
    /// **For an act's final line, its time** (Spec section 8, the two
    /// clocks): its `act`, its start's wall reading and its duration, and the
    /// end's wall reading, which stands as the line's `wall_ms`. Absent on an
    /// intermediate line.
    pub timed: Option<Timed>,
    /// **For an act's final line, its record's queuing where it failed**
    /// (Spec section 8): `unqueued` or `unrestored` with the reasons. Absent
    /// where the record was queued and on a read's line, which queues none.
    pub queued: Option<crate::acts::Queuing>,
}

/// **What a `lay-schema`'s line names beside the sha256 and the byte count**
/// (Spec section 4, the schema, laid, step 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaLogged {
    pub version: u64,
    pub origin: String,
    /// `file`, `key`, `both` or `neither`.
    pub wrote: &'static str,
}

/// An act's final line's time (Spec section 8).
#[derive(Debug, Clone)]
pub struct Timed {
    /// Absent where the act's identifier was not drawn.
    pub act: Option<String>,
    pub started_ms: u64,
    /// Absent where either monotonic reading failed.
    pub elapsed_ms: Option<u64>,
    pub ended_wall_ms: u64,
}

/// The log's writer: this crate's own file with this crate's own writer, a
/// logging framework being a second account with its own schema.
#[derive(Debug)]
pub struct OperationsLog {
    file: std::fs::File,
}

/// **Opens a log this crate appends to as root**, `admin.log`, `worker.log`
/// or the member's `state.log`, per Spec sections 6 and 8: created `0640`
/// where absent, **never through a link at its name**, opened non-blocking so
/// a FIFO planted at the name cannot hold the verb, and refused unless it is a
/// regular file with one link, owned by this crate's uid or `owner`'s (#98),
/// close-on-exec at creation like every descriptor this crate holds. Where `owner` is given the file is set to that uid and gid and
/// `0640` through the open descriptor, the operator's logs being the
/// operator's to read.
pub fn open_append(path: &Path, owner: Option<(u32, u32)>) -> std::io::Result<std::fs::File> {
    use std::os::fd::AsRawFd;
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(std::io::Error::other)?;
    let flags = nix::libc::O_WRONLY
        | nix::libc::O_APPEND
        | nix::libc::O_CREAT
        | nix::libc::O_NOFOLLOW
        | nix::libc::O_NONBLOCK
        | nix::libc::O_CLOEXEC;
    // SAFETY: open with a NUL-terminated path and a mode for O_CREAT.
    let fd = unsafe { nix::libc::open(c_path.as_ptr(), flags, 0o640 as nix::libc::c_uint) };
    if fd == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the number was just opened and is owned by nothing else.
    let file = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    let opened = file.metadata()?;
    if !opened.file_type().is_file() {
        return Err(std::io::Error::other("a log is a regular file"));
    }
    // **One link, and owned by this crate or the owner asked for** (#98;
    // Spec section 8), judged on the descriptor before a line is written or
    // the descriptor handed on: `O_NOFOLLOW` refuses a symbolic link and not
    // a hard one, so a log name hard-linked to another file (where the
    // kernel's protected hard links are off) is refused here, as is a file
    // another principal made at the name.
    {
        use std::os::unix::fs::MetadataExt;
        log_standing(
            opened.nlink(),
            opened.uid(),
            nix::unistd::geteuid().as_raw(),
            owner.map(|(uid, _)| uid),
        )
        .map_err(std::io::Error::other)?;
    }
    // **And carries no access entry beyond its mode** (#99 area 2, H5;
    // #107): an entry granting the member read survives the 0640 set below,
    // hidden under the mask, so such a log is refused rather than written.
    match crate::carries_access_entries_fd(std::os::fd::AsFd::as_fd(&file)) {
        Ok(false) => {}
        Ok(true) => {
            return Err(std::io::Error::other(
                "a log carries an access-control entry beyond its mode",
            ));
        }
        Err(e) => return Err(std::io::Error::from(e)),
    }
    let raw = file.as_raw_fd();
    if let Some((uid, gid)) = owner {
        // SAFETY: fchown and fchmod on the descriptor just opened.
        let set =
            unsafe { nix::libc::fchown(raw, uid, gid) == 0 && nix::libc::fchmod(raw, 0o640) == 0 };
        if !set {
            return Err(std::io::Error::last_os_error());
        }
    }
    // SAFETY: fcntl on the descriptor just opened, clearing O_NONBLOCK now
    // that it is known to be a regular file.
    unsafe {
        let status = nix::libc::fcntl(raw, nix::libc::F_GETFL);
        if status == -1
            || nix::libc::fcntl(raw, nix::libc::F_SETFL, status & !nix::libc::O_NONBLOCK) == -1
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(file)
}

/// The size at which a process's log turns over, Spec section 8.
pub const TURNOVER: u64 = 10 * 1024 * 1024;

/// **Opens a process's log and turns it over at [`TURNOVER`]** (Spec section
/// 8; #1005): `worker.log`, `state.log` and `shell-con.log`, each opened at a
/// load, and never `admin.log`, which stays whole.
///
/// The log is opened and judged by [`open_append`]. Where it is at the size or
/// past it, it is renamed to its name with `.1`, which replaces an older one,
/// and a new log is opened at the name. **A turnover that fails refuses
/// nothing**: the log is answered as it stands, with the reason beside it for
/// the caller to write to `admin.log`.
pub fn open_turning(
    path: &Path,
    owner: Option<(u32, u32)>,
) -> std::io::Result<(std::fs::File, Option<String>)> {
    let standing = open_append(path, owner)?;
    let bytes = match standing.metadata() {
        Ok(opened) => opened.len(),
        Err(e) => return Ok((standing, Some(unturned(path, &e)))),
    };
    if bytes < TURNOVER {
        return Ok((standing, None));
    }
    let mut older = path.as_os_str().to_owned();
    older.push(".1");
    Ok(turn_over(path, Path::new(&older), standing, || {
        open_append(path, owner)
    }))
}

/// Renames the standing log to `older` and answers the new one that `open`
/// makes. Where that fails the standing one takes its name again, so that the
/// log a process writes to is the one at the name.
fn turn_over(
    path: &Path,
    older: &Path,
    standing: std::fs::File,
    open: impl FnOnce() -> std::io::Result<std::fs::File>,
) -> (std::fs::File, Option<String>) {
    if let Err(e) = std::fs::rename(path, older) {
        return (standing, Some(unturned(path, &e)));
    }
    match open() {
        Ok(new) => (new, None),
        Err(e) => {
            let mut said = unturned(path, &e);
            if let Err(e) = std::fs::rename(older, path) {
                said.push_str(&format!(", and it stands as {}: {e}", older.display()));
            }
            (standing, Some(said))
        }
    }
}

/// The words of a turnover that failed.
fn unturned(path: &Path, why: &std::io::Error) -> String {
    format!("{} did not turn over: {why}", path.display())
}

/// **The opened log's standing** (#98): one link, and owned by `creator`,
/// this crate's euid, which a file this open made carries, or by the owner
/// asked for. Answers the refusal's words otherwise.
fn log_standing(
    links: u64,
    uid: u32,
    creator: u32,
    owner: Option<u32>,
) -> Result<(), &'static str> {
    if links != 1 {
        return Err("a log has exactly one link");
    }
    if uid != creator && owner != Some(uid) {
        return Err("a log is owned by this crate's uid or the owner asked for");
    }
    Ok(())
}

impl OperationsLog {
    /// Opens the agent's `admin.log` for appending, owned by `owner`, per
    /// section 8, through `open_append`.
    pub fn open(path: &Path, owner: Option<(u32, u32)>) -> std::io::Result<Self> {
        Ok(OperationsLog {
            file: open_append(path, owner)?,
        })
    }

    /// Appends one act as one JSON line, **written in one `write`**, so a
    /// line never interleaves with another writer's under `O_APPEND`.
    pub fn record(&mut self, act: &Act) -> std::io::Result<()> {
        let mut line = serde_json::Map::new();
        let wall = act
            .timed
            .as_ref()
            .map_or_else(wall_ms, |timed| timed.ended_wall_ms);
        line.insert("wall_ms".into(), wall.into());
        if let Some(timed) = &act.timed {
            if let Some(id) = &timed.act {
                line.insert("act".into(), id.clone().into());
            }
            line.insert("started_ms".into(), timed.started_ms.into());
            if let Some(elapsed) = timed.elapsed_ms {
                line.insert("elapsed_ms".into(), elapsed.into());
            }
        }
        line.insert("command".into(), act.command.clone().into());
        line.insert("uid".into(), act.uid.into());
        line.insert("verb".into(), act.verb.into());
        line.insert("agent".into(), act.agent.clone().into());
        line.insert("outcome".into(), act.outcome.clone().into());
        if let Some(spu) = &act.spu {
            line.insert("spu".into(), spu.clone().into());
        }
        if let Some((sha256, bytes)) = &act.laid {
            line.insert("sha256".into(), sha256.clone().into());
            line.insert("bytes".into(), (*bytes).into());
        }
        if let Some(entries) = &act.entries {
            line.insert(
                "entries".into(),
                serde_json::json!({"count": entries.count, "sha256": entries.sha256}),
            );
        }
        if !act.after.is_empty() {
            line.insert("after".into(), act.after.clone().into());
        }
        if act.emptied {
            line.insert("conversations".into(), "emptied".into());
        }
        if let Some((run, turn)) = &act.held {
            line.insert("run".into(), run.clone().into());
            line.insert("turn".into(), turn.clone().into());
        }
        if let Some((channel, conversation)) = &act.setting {
            line.insert("channel".into(), (*channel).into());
            line.insert("conversation".into(), conversation.clone().into());
        }
        if let Some((name, cap)) = &act.named {
            line.insert("loop".into(), name.clone().into());
            if let Some(cap) = cap {
                line.insert("max_decodes".into(), (*cap).into());
            }
        }
        if let Some(schema) = &act.schema {
            line.insert(
                "schema".into(),
                serde_json::json!({
                    "version": schema.version,
                    "origin": schema.origin,
                    "wrote": schema.wrote,
                }),
            );
        }
        match &act.queued {
            None | Some(crate::acts::Queuing::Queued) => {}
            Some(crate::acts::Queuing::Unqueued(why)) => {
                line.insert("unqueued".into(), why.clone().into());
            }
            Some(crate::acts::Queuing::Unrestored { write, truncate }) => {
                line.insert(
                    "unrestored".into(),
                    serde_json::json!({"write": write, "truncate": truncate}),
                );
            }
        }
        let mut rendered = serde_json::to_string(&serde_json::Value::Object(line))
            .map_err(std::io::Error::other)?;
        rendered.push('\n');
        // A short write is the line's failure and is never made whole by a
        // second one, which another writer's line could come before.
        let wrote = self.file.write(rendered.as_bytes())?;
        if wrote < rendered.len() {
            return Err(std::io::Error::other(format!(
                "the log took {wrote} of a line's {} bytes",
                rendered.len()
            )));
        }
        Ok(())
    }
}

/// Milliseconds since the epoch, the line's wall time.
fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
