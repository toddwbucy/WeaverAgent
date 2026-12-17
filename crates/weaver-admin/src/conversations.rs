//! **`conversations`, each channel's current conversation, and
//! `set-conversation`**, per `weaver-admin-Spec` section 4 (a channel's
//! conversation) and `weaver-admin-operator-contract` section 8.19, whose
//! state table is the authority. The file is the operator's setting, not
//! state: it survives an unload, a serving load hands it on the enter, and
//! every act that may change the routes empties it.

use crate::ServiceConfig;
use crate::channel::{ChannelFault, Coordination};
use std::cell::Cell;
use std::os::fd::BorrowedFd;
use weaver_types::conversation::{CONVERSATIONS_HELD, ConversationLine};
use weaver_types::{
    ConversationAt, ConversationInput, ExchangeId, LifecycleAnswer, LifecycleDirective,
    LifecycleRefusal, Opener, Payload, Position,
};

/// The file's name beneath the territory.
pub(crate) const FILE: &str = "conversations";

/// The temporary a setting is written to before its rename.
const PARTIAL: &str = "conversations.partial";
/// **The record an install's `Seeding` run leaves in the territory** while a
/// save point it may take could still become the next load's
/// (`weaver-admin-Spec` section 4, a channel's conversation): written
/// directly before the emptying, removed once the install answers or a
/// serving load has published the room, and judged stale by
/// `set-conversation` once no run holds the run lock and the room is drained.
/// It stands beside `conversations` and the member's room, so it survives a
/// reboot as the room's save point does, where the run directory does not.
pub(crate) const PENDING: &str = "seeding.pending";

/// The temporary the record is written to before its rename.
const PENDING_PARTIAL: &str = "seeding.pending.partial";

/// **The file's bound**: [`CONVERSATIONS_HELD`] lines at their longest, 127
/// bytes and a newline each.
const FILE_BOUND: u64 = CONVERSATIONS_HELD as u64 * 128;

/// **How long the line waits for a serving worker's answer** (section 8.19).
pub(crate) const SET_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

thread_local! {
    /// **Whether this thread's act emptied the file**, for its `admin.log`
    /// line (`weaver-admin-Spec` section 4): one act runs on one thread, the
    /// binary's main one and each test's own.
    static EMPTIED: Cell<bool> = const { Cell::new(false) };
    /// **The setting this thread's act read**, for its `admin.log` line
    /// (section 8.19, the record).
    static SETTING: std::cell::RefCell<Option<(u64, Option<String>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The setting this act read, the note taken, so the final line names it
/// once.
pub(crate) fn take_setting() -> Option<(u64, Option<String>)> {
    SETTING.with(|setting| setting.borrow_mut().take())
}

/// **Whether this act emptied `conversations`**, the note taken, so the
/// final line names it once.
pub(crate) fn take_emptied() -> bool {
    EMPTIED.with(|emptied| emptied.replace(false))
}

/// **`conversations` read and judged**: absent reads as none; a file that
/// stands is judged as the schema file is (root's, the access group's, mode
/// `0640`, one link, no access entry), refusing `BoundaryUnverified`, then by
/// the floor's grammar, refusing `ConfigInvalid` naming `conversations`.
pub(crate) fn read(
    territory: BorrowedFd<'_>,
    access_gid: u32,
) -> Result<Vec<ConversationLine>, LifecycleRefusal> {
    let Some(bytes) = crate::schema_lay::read_owned(territory, FILE, access_gid, FILE_BOUND)?
    else {
        return Ok(Vec::new());
    };
    // **The read stops one byte past the bound, and the grammar refuses what
    // it read**: 64 lines of at most 128 bytes each are the bound, so a file
    // past it holds a 65th line or a line past its longest, and no further
    // length check could answer otherwise.
    weaver_types::conversation::judge_file(&bytes).map_err(|why| {
        diag!("weaver-admin: the territory's {FILE} does not judge: {why}");
        LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(FILE.into())),
        }
    })
}

/// **The lines kept, by a temporary and a rename** (`weaver-admin-Spec`
/// section 4): the temporary written root's, grouped to the access group,
/// mode `0640` and synced, renamed over the file, and the territory synced.
/// No line left removes the file. A failure refuses `BoundaryUnverified`:
/// before the rename, nothing changed; after it, said on standard error with
/// the file replaced.
pub(crate) fn write(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    lines: &[ConversationLine],
) -> Result<(), LifecycleRefusal> {
    let refuse = |why: String| {
        diag!("weaver-admin: {FILE}: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    if lines.is_empty() {
        return remove(territory).map_err(|(_, why)| refuse(why));
    }
    let bytes = weaver_types::conversation::spell_file(lines);
    crate::schema_lay::write_partial(territory, PARTIAL, owner, &bytes).map_err(refuse)?;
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

/// The file removed, and the territory synced where it stood. A failure
/// carries whether the file is gone: `true` where the unlink happened and
/// only the sync failed, so the caller never says nothing changed.
fn remove(territory: BorrowedFd<'_>) -> Result<(), (bool, String)> {
    match nix::unistd::unlinkat(territory, FILE, nix::unistd::UnlinkatFlags::NoRemoveDir) {
        Ok(()) => nix::unistd::fsync(territory).map_err(|e| {
            (
                true,
                format!("{FILE} is removed, and the territory is not synced: {e}"),
            )
        }),
        Err(nix::errno::Errno::ENOENT) => Ok(()),
        Err(e) => Err((false, format!("{FILE} is not removed: {e}"))),
    }
}

/// **Every setting emptied, by an act that may change the routes**
/// (`weaver-admin-Spec` section 4): `install-state` and `install-tables`
/// directly before their `Seeding` run stands, and `restore` once its name
/// is the next load's, each under its locks. A file that will not go refuses
/// `BoundaryUnverified`. The act's `admin.log` line names it once emptied,
/// the file standing or not, and also where the file went and only the
/// territory's sync failed, so a refused act never hides settings it removed.
pub(crate) fn empty(config: &ServiceConfig) -> Result<(), LifecycleRefusal> {
    remove(config.territory_fd()?).map_err(|(gone, why)| {
        if gone {
            EMPTIED.with(|emptied| emptied.set(true));
            diag!("weaver-admin: {FILE}: {why}; every channel's conversation is emptied");
        } else {
            diag!("weaver-admin: {FILE}: {why}; the act changes nothing");
        }
        LifecycleRefusal::BoundaryUnverified
    })?;
    EMPTIED.with(|emptied| emptied.set(true));
    Ok(())
}

/// **The record written** in the territory, naming the verb, before an
/// install's `Seeding` run empties the settings, as `conversations` is
/// written: a temporary root's, grouped to the access group, mode `0640` and
/// synced, renamed over the record, and the territory synced. A record that
/// will not write or sync refuses `BoundaryUnverified` with nothing emptied.
pub(crate) fn mark_pending(config: &ServiceConfig, verb: &str) -> Result<(), LifecycleRefusal> {
    let refuse = |why: String| {
        diag!("weaver-admin: {verb}: {why}; the act changes nothing");
        LifecycleRefusal::BoundaryUnverified
    };
    let territory = config.territory_fd()?;
    crate::schema_lay::write_partial(
        territory,
        PENDING_PARTIAL,
        config.file_owner(),
        format!("{verb}\n").as_bytes(),
    )
    .map_err(&refuse)?;
    if let Err(e) = nix::fcntl::renameat(territory, PENDING_PARTIAL, territory, PENDING) {
        let _ = crate::schema_lay::remove_stale(territory, PENDING_PARTIAL);
        return Err(refuse(format!("{PENDING_PARTIAL} is not renamed: {e}")));
    }
    nix::unistd::fsync(territory).map_err(|e| {
        refuse(format!(
            "{PENDING} is written, and the territory is not synced: {e}"
        ))
    })
}

/// **An install's `Seeding` run empties the settings, its record first**
/// (`weaver-admin-Spec` section 4, a channel's conversation): the record
/// written and synced, then every setting emptied, so no setting is gone
/// with no record of the run that may bring new routes. A record that will
/// not write empties nothing.
pub(crate) fn mark_then_empty(config: &ServiceConfig, verb: &str) -> Result<(), LifecycleRefusal> {
    mark_pending(config, verb)?;
    empty(config)
}

/// **The record removed** from the territory, and the territory synced, once
/// nothing an install's run took can still become the next load's. A removal
/// that fails is said and left: the record is judged stale again at the next
/// `set-conversation`, so a missed removal costs a refusal, never a stale
/// setting.
pub(crate) fn settle(config: &ServiceConfig) {
    let territory = match config.territory_fd() {
        Ok(territory) => territory,
        Err(_) => {
            diag!("weaver-admin: {PENDING} is not removed: the territory does not open");
            return;
        }
    };
    match nix::unistd::unlinkat(territory, PENDING, nix::unistd::UnlinkatFlags::NoRemoveDir) {
        Ok(()) => {
            if let Err(e) = nix::unistd::fsync(territory) {
                diag!("weaver-admin: {PENDING} is removed, and the territory is not synced: {e}");
            }
        }
        Err(nix::errno::Errno::ENOENT) => {}
        Err(e) => diag!("weaver-admin: {PENDING} is not removed ({e})"),
    }
}

/// **An install that answered settles its record, under its own invocation
/// lock** (Spec section 4, a channel's conversation): its `Seeding` run's save
/// point is published and the run has left, so nothing it took can still
/// become a later load's. Each install calls it before its invocation guard
/// drops, so a second install cannot write its own record between this one's
/// answer and the settle and lose it to that settle. A refusal leaves the
/// record to be judged at the next `set-conversation` or settled by the next
/// serving load.
pub(crate) fn settle_answered<T>(
    config: &ServiceConfig,
    answered: Result<T, LifecycleRefusal>,
) -> Result<T, LifecycleRefusal> {
    if answered.is_ok() {
        settle(config);
    }
    answered
}

/// **An install's `Seeding` run that has not concluded refuses the setting**
/// (`weaver-admin-operator-contract` section 8.19, the planning seat's answer
/// of 2026-12-17): where the record stands and a run holds the run lock, or
/// the room holds a save point not yet published, `InvocationInFlight`, said
/// on standard error, nothing kept, since that run's save point may bring
/// routes that number the channels otherwise. A record with the lock free and
/// the room drained is stale and removed. Taken under the invocation lock, so
/// no verb takes the run lock beside the look.
fn refuse_unconcluded(config: &ServiceConfig) -> Result<(), LifecycleRefusal> {
    let territory = config.territory_fd()?;
    match nix::sys::stat::fstatat(territory, PENDING, nix::fcntl::AtFlags::AT_SYMLINK_NOFOLLOW) {
        Ok(_) => {}
        Err(nix::errno::Errno::ENOENT) => return Ok(()),
        Err(e) => {
            diag!("weaver-admin: set-conversation: {PENDING} does not read ({e})");
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
    }
    let held = crate::start::take_run_lock(&config.run_directory())?.is_none();
    let waiting = crate::save_points::room_holds_finished(territory)?;
    if held || waiting {
        diag!(
            "weaver-admin: set-conversation: an install's Seeding run has not concluded; unload or load the agent first"
        );
        return Err(LifecycleRefusal::InvocationInFlight);
    }
    settle(config);
    Ok(())
}

/// **`set-conversation`'s input**: the one line read to its end within its
/// bound, or `ConversationRefused` naming `input`, said on standard error.
fn read_input(mut input: impl std::io::Read) -> Result<(u64, Option<String>), LifecycleRefusal> {
    let refused = |why: &str| {
        diag!("weaver-admin: set-conversation: the standard input names no setting: {why}");
        LifecycleRefusal::ConversationRefused {
            cause: ConversationInput::Input,
        }
    };
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 256];
    loop {
        match input.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > weaver_types::conversation::SETTING_INPUT_BOUND {
                    return Err(refused("it passes 128 bytes"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(refused(&format!("it does not read ({e})"))),
        }
    }
    weaver_types::conversation::read_setting(&bytes).map_err(refused)
}

/// **`set-conversation`** (`weaver-admin-Spec` section 4, a channel's
/// conversation): the line read, the invocation lock taken, the setting kept
/// first, then a serving worker told. `at` is `next_turn` where the worker
/// took it and `next_load` otherwise, the setting kept in every case.
pub(crate) fn set(
    config: &ServiceConfig,
    input: impl std::io::Read,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let (channel, conversation) = read_input(input)?;
    SETTING.with(|setting| *setting.borrow_mut() = Some((channel, conversation.clone())));
    let _invocation = crate::start::take_invocation_lock(
        &config.run_directory(),
        crate::verb_table::HolderVerb::SetConversation,
    )?;
    refuse_unconcluded(config)?;
    let uid = crate::invocation_cause().uid;
    keep(config, channel, conversation.as_deref(), uid)?;
    let at = match crate::dial_worker(config) {
        Ok(mut coordination) => tell(
            &mut coordination,
            channel,
            conversation.clone(),
            uid,
            SET_BOUND,
        ),
        Err(ChannelFault::WrongPeer { .. }) => {
            diag!(
                "weaver-admin: set-conversation: the coordination socket's peer is not the agent's worker; the setting is kept for the next load"
            );
            ConversationAt::NextLoad
        }
        Err(_) => ConversationAt::NextLoad,
    };
    Ok(LifecycleAnswer::ConversationKept {
        channel,
        conversation,
        at,
    })
}

/// **The setting kept**: the file read and judged, the channel's line
/// replaced, added or removed, and written back. A 65th channel refuses
/// `ConversationRefused` naming `count`, nothing written.
pub(crate) fn keep(
    config: &ServiceConfig,
    channel: u64,
    conversation: Option<&str>,
    uid: u32,
) -> Result<(), LifecycleRefusal> {
    let territory = config.territory_fd()?;
    let lines = read(territory, config.access_gid)?;
    let Some(kept) = weaver_types::conversation::apply(&lines, channel, conversation, uid) else {
        diag!(
            "weaver-admin: set-conversation: {CONVERSATIONS_HELD} channels hold a conversation already; clear one first"
        );
        return Err(LifecycleRefusal::ConversationRefused {
            cause: ConversationInput::Count,
        });
    };
    write(territory, config.file_owner(), &kept)
}

/// **The eighth exchange**: `SetConversation` sent and the close read within
/// `bound`. `ConversationTaken` naming the channel is `next_turn`; anything
/// else, `OutOfOrder`, a close that does not come or a broken channel, is
/// `next_load`, since the setting is already kept.
pub(crate) fn tell(
    channel: &mut Coordination,
    position: u64,
    conversation: Option<String>,
    uid: u32,
    bound: std::time::Duration,
) -> ConversationAt {
    let ordinal = channel.next_ordinal();
    if channel
        .send_directive(
            ordinal,
            LifecycleDirective::SetConversation {
                channel: position,
                conversation,
                uid,
            },
        )
        .is_err()
    {
        return ConversationAt::NextLoad;
    }
    match channel.recv_within(bound) {
        Ok(closed)
            if closed.exchange
                == (ExchangeId {
                    opener: Opener::Admin,
                    ordinal,
                })
                && closed.position == Position::Close
                && closed.payload
                    == Payload::Answer(LifecycleAnswer::ConversationTaken {
                        channel: position,
                    }) =>
        {
            ConversationAt::NextTurn
        }
        _ => ConversationAt::NextLoad,
    }
}

#[cfg(test)]
mod tests;
