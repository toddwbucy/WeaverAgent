//! **`release-turn` and `refuse-turn`**, per `weaver-admin-Spec` section 4
//! (the held turn) and `weaver-admin-operator-contract` section 8.17, whose
//! state table is the authority: one line on standard input naming the held
//! turn, no lock taken and no state judged, the seventh exchange opened on the
//! agent's coordination socket with the answer of the line's name, and the
//! harness's answer carried back.

use crate::ServiceConfig;
use crate::channel::{ChannelFault, Coordination};
use weaver_types::{
    ExchangeId, HoldAnswer, HoldInput, LifecycleAnswer, LifecycleDirective, LifecycleRefusal,
    Opener, Payload, Position,
};

thread_local! {
    /// **The held turn this thread's act named**, for its `admin.log` line
    /// (section 8.17, the record): one act runs on one thread.
    static NOTED: std::cell::RefCell<Option<(String, String)>> =
        const { std::cell::RefCell::new(None) };
}

/// The held turn this act named, the note taken, so the final line names it
/// once.
pub(crate) fn take_noted() -> Option<(String, String)> {
    NOTED.with(|noted| noted.borrow_mut().take())
}

/// **How long the line waits for the harness's answer** (section 8.17).
pub(crate) const HOLD_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// **The held turn's answer read from standard input**: the run and the turn,
/// or `HoldAnswerRefused` naming the part that failed, said on standard error.
pub(crate) fn read(
    verb: &str,
    mut input: impl std::io::Read,
) -> Result<(String, String), LifecycleRefusal> {
    use weaver_types::conversation::{HOLD_INPUT_BOUND, HoldFault, read_hold};
    let refused = |cause: HoldInput, why: &str| {
        diag!("weaver-admin: {verb}: the standard input names no held turn: {why}");
        LifecycleRefusal::HoldAnswerRefused { cause }
    };
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 512];
    loop {
        match input.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > HOLD_INPUT_BOUND {
                    return Err(refused(HoldInput::Input, "it passes its bound"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                return Err(refused(
                    HoldInput::Input,
                    &format!("it does not read ({e})"),
                ));
            }
        }
    }
    read_hold(&bytes).map_err(|(fault, why)| {
        let cause = match fault {
            HoldFault::Input => HoldInput::Input,
            HoldFault::Run => HoldInput::Run,
            HoldFault::Turn => HoldInput::Turn,
        };
        refused(cause, why)
    })
}

/// **`release-turn` or `refuse-turn`**, by `answer`: the line read, then the
/// worker dialed and asked. A dial no worker accepts answers `Unanswered`, as
/// does a worker that does not answer within [`HOLD_BOUND`]; a peer that is
/// not the agent's worker refuses `BoundaryUnverified`.
pub(crate) fn answer(
    config: &ServiceConfig,
    answer: HoldAnswer,
    input: impl std::io::Read,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let verb = match answer {
        HoldAnswer::Release => "release-turn",
        HoldAnswer::Refuse => "refuse-turn",
    };
    let (run, turn) = read(verb, input)?;
    NOTED.with(|noted| *noted.borrow_mut() = Some((run.clone(), turn.clone())));
    let mut coordination = crate::dial_worker(config).map_err(|fault| match fault {
        ChannelFault::WrongPeer { .. } => LifecycleRefusal::BoundaryUnverified,
        _ => {
            diag!("weaver-admin: {verb}: no worker accepts the dial");
            LifecycleRefusal::Unanswered
        }
    })?;
    ask(
        &mut coordination,
        answer,
        run,
        turn,
        crate::invocation_cause().uid,
        HOLD_BOUND,
    )
}

/// **The seventh exchange**: `HeldTurn` sent, the close read within `bound`.
/// `TurnReleased` or `TurnRefused` naming the asked run and turn is the
/// answer; `NotHeld` from `NotHeld` and from every `OutOfOrder`, since the
/// line reads no state and a leave pending holds no turn it may answer; any
/// other close refuses `Malformed`.
pub(crate) fn ask(
    channel: &mut Coordination,
    answer: HoldAnswer,
    run: String,
    turn: String,
    uid: u32,
    bound: std::time::Duration,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let ordinal = channel.next_ordinal();
    channel
        .send_directive(
            ordinal,
            LifecycleDirective::HeldTurn {
                answer,
                run: run.clone(),
                turn: turn.clone(),
                uid,
            },
        )
        .map_err(|_| LifecycleRefusal::Unanswered)?;
    // **A close that does not come in time, or a channel that breaks, is no
    // answer**: the line reads no state, so either is `Unanswered`.
    let closed = channel
        .recv_within(bound)
        .map_err(|_| LifecycleRefusal::Unanswered)?;
    if closed.exchange
        != (ExchangeId {
            opener: Opener::Admin,
            ordinal,
        })
        || closed.position != Position::Close
    {
        return Err(LifecycleRefusal::Malformed);
    }
    let same = |r: &str, t: &str| r == run && t == turn;
    match closed.payload {
        Payload::Answer(LifecycleAnswer::TurnReleased { run: r, turn: t })
            if answer == HoldAnswer::Release && same(&r, &t) =>
        {
            Ok(LifecycleAnswer::TurnReleased { run: r, turn: t })
        }
        Payload::Answer(LifecycleAnswer::TurnRefused { run: r, turn: t })
            if answer == HoldAnswer::Refuse && same(&r, &t) =>
        {
            Ok(LifecycleAnswer::TurnRefused { run: r, turn: t })
        }
        Payload::Refusal(LifecycleRefusal::NotHeld { .. } | LifecycleRefusal::OutOfOrder) => {
            Err(LifecycleRefusal::NotHeld { run, turn })
        }
        _ => Err(LifecycleRefusal::Malformed),
    }
}

#[cfg(test)]
mod tests;
