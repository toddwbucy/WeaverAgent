//! **`fork` and `end-fork`: an earlier turn beside the run that stands**
//! (`weaver-admin-Spec` section 4.3, `weaver-admin-operator-contract` section
//! 8.23). Admin judges what it is given, names the side run, opens that run's
//! intake and directs the worker, which does the rest
//! (`weaver-coordinator-Spec` section 6.3).
//!
//! **Neither writes the marker, `conversations`, the manifest or the member's
//! room**, so the next `load` knows of no fork.

use std::io::Read;
use std::os::fd::AsFd;
use std::time::Duration;

use weaver_types::replay_stream::{ForkCut, ForkStanding};
use weaver_types::{
    AgentName, ExchangeId, ForkInput, LifecycleAnswer, LifecycleDirective, LifecycleRefusal,
    Lineage, Opener, OrganEnvelope, Payload, Position,
};

use crate::channel::{self, ChannelFault, Coordination};
use crate::replay::{self, Laid, Replay};
use crate::verb_table::{self, HolderVerb};
use crate::{ServiceConfig, acts, inventory, save_points, sink};

/// Where the kernel says what memory is free.
const MEMINFO: &str = "/proc/meminfo";

/// The most copies of the state that the member holds for a moment while it
/// makes the second set (step 5).
const COPIES: u64 = 3;

/// **`fork`** (Spec section 4.3), its steps in that section's order.
pub(crate) fn fork(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl Read,
    laid: &mut Laid,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    // 1. The input, before a lock.
    let replay = replay::read_fork(input).map_err(of_a_fork)?;
    replay.admit(config, "fork", agent, laid)?;
    // 2. The invocation lock, beside the run that stands.
    let _invocation = stand_beside(config, HolderVerb::Fork)?;
    // 3. The declared model and context.
    let source = crate::read_declaration(config)?;
    let declared = inventory::parse_declaration(&source)?;
    replay.judge_declared(&declared).map_err(of_a_fork)?;
    // 4. The save point.
    let (save_point, lineage) = save_point(config, &replay)?;
    // 5. The room.
    let over = match replay.state_bytes() {
        Some(bytes) => bytes,
        None => save_points::newest_changes_bytes(config.territory_fd()?)?,
    };
    let bytes = save_point
        .metadata()
        .map_err(|_| LifecycleRefusal::BoundaryUnverified)?
        .len();
    judge_room(
        bytes,
        over,
        &std::fs::read_to_string(MEMINFO).unwrap_or_default(),
    )?;
    // 6. The side intake.
    let side = sink::open_side(agent)?;
    // 7. The directive.
    let mut run =
        channel::mint_run_reference(&agent.0).ok_or(LifecycleRefusal::BoundaryUnverified)?;
    run.0.push_str(replay.run_suffix());
    let streams = acts::sealed_memfd(c"weaver-fork", &replay.bytes).map_err(|why| {
        diag!("weaver-admin: the fork's memfd: {why}");
        LifecycleRefusal::DescriptorsUnusable
    })?;
    let directive = LifecycleDirective::Fork {
        cause: crate::invocation_cause(),
        run: run.clone(),
        replay: Box::new(replay.named()),
        lineage,
    };
    let answer = ask(config, directive, |channel, envelope| {
        channel.send_with_sink(
            envelope,
            side.as_fd(),
            Some(streams.as_fd()),
            Some(save_point.as_fd()),
            None,
            None,
        )
    })?;
    match answer {
        LifecycleAnswer::Forking { run: ref side, .. } if *side == run.0 => Ok(answer),
        _ => Err(LifecycleRefusal::Malformed),
    }
}

/// **`end-fork`** (Spec section 4.3). It reads nothing.
pub(crate) fn end(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let _invocation = stand_beside(config, HolderVerb::EndFork)?;
    let answer = ask(config, LifecycleDirective::EndFork, |channel, envelope| {
        channel.send(envelope)
    })?;
    match answer {
        LifecycleAnswer::ForkEnded { .. } => Ok(answer),
        _ => Err(LifecycleRefusal::Malformed),
    }
}

/// The invocation lock, with a worker standing that can be directed. **The run
/// is noted for the act's record.** Whether it serves, is at rest and stands in
/// a fork is the worker's to say.
fn stand_beside(
    config: &ServiceConfig,
    verb: HolderVerb,
) -> Result<crate::start::InvocationLock, LifecycleRefusal> {
    let invocation = crate::start::take_invocation_lock(&config.run_directory(), verb)?;
    let (seen, _) = crate::see_run(config)?;
    // A fork is directed wherever a save point is.
    match verb_table::act(verb_table::Verb::SavePoint, verb_table::class_of(seen)) {
        verb_table::VerbAction::DirectSavePoint => {}
        _ => {
            diag!(
                "weaver-admin: {}: no run stands that serves",
                verb.spelled()
            );
            return Err(LifecycleRefusal::OutOfOrder);
        }
    }
    crate::note_standing_run(config);
    Ok(invocation)
}

/// One directive and its answer, within the load's bound: both ways a context
/// is made anew.
fn ask(
    config: &ServiceConfig,
    directive: LifecycleDirective,
    send: impl FnOnce(&Coordination, &OrganEnvelope) -> Result<(), ChannelFault>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let mut coordination = crate::dial_worker(config).map_err(|fault| match fault {
        ChannelFault::WrongPeer { .. } => LifecycleRefusal::BoundaryUnverified,
        _ => LifecycleRefusal::Unanswered,
    })?;
    let ordinal = coordination.next_ordinal();
    send(
        &coordination,
        &OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Admin,
                ordinal,
            },
            position: Position::Open,
            payload: Payload::Directive(directive),
        },
    )
    .map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
    let closed = coordination
        .recv_within(config.load_bound)
        .map_err(|_| LifecycleRefusal::Unanswered)?;
    let asked = ExchangeId {
        opener: Opener::Admin,
        ordinal,
    };
    if closed.exchange != asked || closed.position != Position::Close {
        return Err(LifecycleRefusal::Malformed);
    }
    match closed.payload {
        Payload::Answer(answer) => Ok(answer),
        Payload::Refusal(refusal) => Err(refusal),
        _ => Err(LifecycleRefusal::Malformed),
    }
}

/// **The save point under the second set**, with the cut in its lineage: the
/// one the ask names, or the one the member's file follows, which is the
/// manifest's latest, since each save point of a run ends its file and nothing
/// else enters the manifest while a run stands.
fn save_point(
    config: &ServiceConfig,
    replay: &Replay,
) -> Result<(std::fs::File, Lineage), LifecycleRefusal> {
    let selected = if replay.state_bytes().is_some() {
        replay.select(|digest| crate::select_save_point_of(config, digest))?
    } else {
        crate::select_save_point(config)?.map(|mut selected| {
            replay.branch(&mut selected.lineage);
            selected
        })
    };
    let Some(selected) = selected else {
        diag!("weaver-admin: fork: no save point stands under the run");
        return Err(LifecycleRefusal::NoSavePoint);
    };
    Ok((std::fs::File::from(selected.descriptor), selected.lineage))
}

/// **The room, judged roughly** (step 5): only a clear lack refuses, and a
/// machine that does not say what is free refuses nothing.
fn judge_room(save_point: u64, over: u64, meminfo: &str) -> Result<(), LifecycleRefusal> {
    let Some(free) = free_of(meminfo) else {
        diag!("weaver-admin: fork: {MEMINFO} does not say what is free, so the room is not judged");
        return Ok(());
    };
    let needed = save_point.saturating_mul(COPIES).saturating_add(over);
    if needed <= free {
        return Ok(());
    }
    diag!(
        "weaver-admin: fork: a second set of the tables needs {needed} bytes and {free} are free"
    );
    Err(LifecycleRefusal::ForkRefused {
        cause: ForkInput::Memory,
        recorded: None,
        declared: None,
        needed: Some(needed),
        free: Some(free),
    })
}

/// The available memory and the free swap together, in bytes.
fn free_of(meminfo: &str) -> Option<u64> {
    let named = |name: &str| -> Option<u64> {
        let line = meminfo
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
        kib.checked_mul(1024)
    };
    named("MemAvailable")?.checked_add(named("SwapFree")?)
}

/// **What fails a replay fails a fork by the fork's own word.**
fn of_a_fork(refusal: LifecycleRefusal) -> LifecycleRefusal {
    match refusal {
        LifecycleRefusal::ReplayRefused {
            cause,
            recorded,
            declared,
        } => LifecycleRefusal::ForkRefused {
            cause: ForkInput::Replay(cause),
            recorded,
            declared,
            needed: None,
            free: None,
        },
        other => other,
    }
}

/// What a leave's wait grows by where a fork stands: the side run's last lines
/// are written before the leave's own legs begin.
pub(crate) fn cut_bound(standing: Option<&ForkStanding>) -> Duration {
    standing.map_or(Duration::ZERO, |_| {
        Duration::from_millis(weaver_types::SIDE_DRAIN_BOUND_MS)
    })
}

thread_local! {
    /// **The fork that this thread's leave cut**: one act runs on one thread.
    static CUT: std::cell::RefCell<Option<ForkCut>> = const { std::cell::RefCell::new(None) };
}

/// Notes what the worker's `Left` said, for the answer and for `admin.log`.
pub(crate) fn note_cut(cut: Option<ForkCut>) {
    CUT.with(|noted| *noted.borrow_mut() = cut);
}

/// **The member `fork_cut`** (operator contract section 8.23), beside whatever
/// an unload answers. Nothing where no fork was cut.
pub(crate) fn cut_member() -> Vec<(&'static str, String)> {
    let cut = CUT.with(|noted| noted.borrow().clone());
    let rendered = cut.and_then(|cut| serde_json::to_string(&cut).ok());
    rendered.map(|cut| ("fork_cut", cut)).into_iter().collect()
}

/// One rendered object with [`cut_member`]'s after its own.
pub(crate) fn with_cut(line: String) -> String {
    crate::with_members(line, &cut_member())
}

#[cfg(test)]
mod tests;
