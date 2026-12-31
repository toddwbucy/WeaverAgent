//! conforms: admin-runs-as-root-or-performs-nothing
//! conforms: admin-answer-and-exit-status-agree
//!
//! The invocation's interface, per `weaver-admin-Spec` section 2: the operator
//! runs the binary with root, one verb per run.
//!
//! **The socket this module carried until 2026-08-05 retired with the service
//! account**, and what replaces it is the process boundary the operating
//! system already draws around an executed program. No listener, no accept
//! loop, no peer predicate, and no threads: one invocation runs one verb and
//! exits.

use weaver_types::{AgentName, LifecycleAnswer, LifecycleRefusal};

/// The status a refusal exits with. Any non-zero value would satisfy the
/// agreement, and one fixed value is what lets a shell test for a refusal
/// without parsing the object.
pub const EXIT_REFUSED: i32 = 1;

/// One verb and the agent it names. Every verb names one: admin is one agent's
/// organ, on the operator's ruling of 2026-10-01, and a verb that answered for
/// several agents would be fleet management, which is not this crate's.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Load(AgentName),
    Unload(AgentName),
    Validate(AgentName),
    Stop(AgentName),
    Show(AgentName),
    /// A save point of the running agent on demand, published at once, as
    /// of A3.2 on the operator's rulings of 2026-10-06 on #1.
    SavePoint(AgentName),
    /// Name the save point the next load restores, read on standard input.
    Restore(AgentName),
    /// The unload that completes without its leave save point.
    ForceUnload(AgentName),
    /// Lay the agent's loop wire file from the frame on standard input, per
    /// `weaver-admin-Spec` section 4.
    InstallLoop(AgentName),
    /// Read the agent's loop wire file back, taking no lock.
    ReadLoop(AgentName),
    /// Remove one laid loop named on standard input, under the invocation
    /// lock, per `weaver-admin-Spec` section 4, `remove-loop`.
    RemoveLoop(AgentName),
    /// Enter the system prompt, or the prompt and the agent's named state,
    /// from the frame on standard input, under one `Seeding` run, per
    /// `weaver-admin-Spec` section 4: `seed` renamed on the operator's ruling
    /// of 2026-12-11.
    InstallState(AgentName),
    /// `install-state`'s alias while the service speaks version 8: the same
    /// verb on its own fixed line.
    Seed(AgentName),
    /// Install the nine tables alone from the frame on standard input, under
    /// one tables-form `Seeding` run that restores the latest save point and
    /// keeps the rest of the agent's state, per `weaver-admin-Spec` section 4,
    /// the nine tables.
    InstallTables(AgentName),
    /// Release a held turn named on standard input, per `weaver-admin-Spec`
    /// section 4, the held turn: no lock, the seventh exchange.
    ReleaseTurn(AgentName),
    /// Refuse a held turn named on standard input, as [`Request::ReleaseTurn`].
    RefuseTurn(AgentName),
    /// Keep a channel's conversation named on standard input and tell a
    /// serving worker, per `weaver-admin-Spec` section 4, a channel's
    /// conversation.
    SetConversation(AgentName),
    /// Set how many save points the agent keeps, or mark one to stay, from
    /// the line on standard input, per `weaver-admin-Spec` section 4, the
    /// save points kept.
    KeepSavePoints(AgentName),
    /// Replay a finished run from the stream on standard input, per
    /// `weaver-admin-Spec` section 4.2.
    Replay(AgentName),
    /// Play on from an earlier turn beside the run that stands, from the
    /// streams on standard input, per `weaver-admin-Spec` section 4.3.
    Fork(AgentName),
    /// End the fork that stands (section 4.3).
    EndFork(AgentName),
    /// Lay the agent's schema file from the frame on standard input and
    /// write the declaration's `[state-schema]`, per `weaver-admin-Spec`
    /// section 4, the schema, laid.
    LaySchema(AgentName),
    /// Read back the prompt the next load seats, taking no lock, per
    /// `weaver-admin-Spec` section 4.
    ReadPrompt(AgentName),
    /// List the save points a load can restore, taking no lock.
    ListSavePoints(AgentName),
    /// The `gate-request` line: make gate-con's key and its certificate
    /// request, per `weaver-admin-Spec` section 4, gate-con's enrollment.
    GateKey(AgentName),
    /// Adopt the console's answer from the frame on standard input into
    /// gate-con's config.
    GateAdopt(AgentName),
    /// Root-only replacement command, admitted by the foundation parser.
    PlanUpdate(AgentName),
    /// Confirm the serving decode binding's base against its declared
    /// `file-type` and `sha256`, reading as root with the agent down, per
    /// `weaver-admin-Spec` section 4, the model's check at pairing.
    CheckModel(AgentName),
}

impl Request {
    /// The verb as the command line names it, the word `parse` reads and
    /// an act's record carries (`weaver-admin-Spec` section 8).
    pub fn verb(&self) -> &'static str {
        match self {
            Request::Load(_) => "load",
            Request::Unload(_) => "unload",
            Request::Validate(_) => "validate",
            Request::Stop(_) => "stop",
            Request::Show(_) => "show",
            Request::SavePoint(_) => "save-point",
            Request::Restore(_) => "restore",
            Request::ForceUnload(_) => "force-unload",
            Request::InstallLoop(_) => "install-loop",
            Request::ReadLoop(_) => "read-loop",
            Request::RemoveLoop(_) => "remove-loop",
            Request::InstallState(_) => "install-state",
            Request::Seed(_) => "seed",
            Request::InstallTables(_) => "install-tables",
            Request::ReleaseTurn(_) => "release-turn",
            Request::RefuseTurn(_) => "refuse-turn",
            Request::SetConversation(_) => "set-conversation",
            Request::KeepSavePoints(_) => "keep-save-points",
            Request::Replay(_) => "replay",
            Request::Fork(_) => "fork",
            Request::EndFork(_) => "end-fork",
            Request::LaySchema(_) => "lay-schema",
            Request::ReadPrompt(_) => "read-prompt",
            Request::ListSavePoints(_) => "list-save-points",
            Request::GateKey(_) => "gate-request",
            Request::GateAdopt(_) => "gate-adopt",
            Request::PlanUpdate(_) => "plan-update",
            Request::CheckModel(_) => "check-model",
        }
    }

    /// The agent the verb names, whose root the invocation reads.
    pub fn agent(&self) -> &AgentName {
        match self {
            Request::Load(agent)
            | Request::Unload(agent)
            | Request::Validate(agent)
            | Request::Stop(agent)
            | Request::Show(agent)
            | Request::SavePoint(agent)
            | Request::Restore(agent)
            | Request::ForceUnload(agent)
            | Request::InstallLoop(agent)
            | Request::InstallState(agent)
            | Request::Seed(agent)
            | Request::InstallTables(agent)
            | Request::ReleaseTurn(agent)
            | Request::RefuseTurn(agent)
            | Request::SetConversation(agent)
            | Request::KeepSavePoints(agent)
            | Request::Replay(agent)
            | Request::Fork(agent)
            | Request::EndFork(agent)
            | Request::LaySchema(agent)
            | Request::ReadLoop(agent)
            | Request::RemoveLoop(agent)
            | Request::ReadPrompt(agent)
            | Request::ListSavePoints(agent)
            | Request::GateKey(agent)
            | Request::GateAdopt(agent)
            | Request::PlanUpdate(agent)
            | Request::CheckModel(agent) => agent,
        }
    }
}

/// **The verb and its agent arrive as arguments**, rather than as a parsed
/// request line: the kernel already delivered them as a vector, and
/// re-encoding them into a wire format would be inventing a wire where no seam
/// crosses.
///
/// A verb this crate does not carry, a missing agent, or a trailing argument
/// is `Malformed`. Nothing is guessed at and no default verb exists.
pub fn parse_arguments<I>(arguments: I) -> Result<Request, LifecycleRefusal>
where
    I: IntoIterator<Item = String>,
{
    parse(arguments, false)
}

/// Replacement command admission; the executable keeps parse_arguments until
/// the coupled serving cutover. No flag or environment variable enables it.
#[allow(dead_code)]
pub(crate) fn parse_foundation_arguments<I>(arguments: I) -> Result<Request, LifecycleRefusal>
where
    I: IntoIterator<Item = String>,
{
    parse(arguments, true)
}

/// Diagnostics for the replacement parser, with the same one-answer stdout
/// contract. This text grants no caller-selected file or stdin interface.
#[allow(dead_code)]
pub(crate) const FOUNDATION_HELP: &str = "weaver-admin plan-update <agent>: root shell only; reads config-root/plan-update.json; no additional argument or stdin";

fn parse<I>(arguments: I, foundation: bool) -> Result<Request, LifecycleRefusal>
where
    I: IntoIterator<Item = String>,
{
    let arguments: Vec<String> = arguments.into_iter().collect();
    let (verb, rest) = arguments.split_first().ok_or(LifecycleRefusal::Malformed)?;

    let named = |rest: &[String]| -> Result<AgentName, LifecycleRefusal> {
        match rest {
            [agent] => Ok(AgentName(agent.clone())),
            _ => Err(LifecycleRefusal::Malformed),
        }
    };

    match verb.as_str() {
        "load" => Ok(Request::Load(named(rest)?)),
        "unload" => Ok(Request::Unload(named(rest)?)),
        "validate" => Ok(Request::Validate(named(rest)?)),
        "stop" => Ok(Request::Stop(named(rest)?)),
        "show" => Ok(Request::Show(named(rest)?)),
        "save-point" => Ok(Request::SavePoint(named(rest)?)),
        "restore" => Ok(Request::Restore(named(rest)?)),
        "force-unload" => Ok(Request::ForceUnload(named(rest)?)),
        "install-loop" => Ok(Request::InstallLoop(named(rest)?)),
        "read-loop" => Ok(Request::ReadLoop(named(rest)?)),
        "remove-loop" => Ok(Request::RemoveLoop(named(rest)?)),
        "install-state" => Ok(Request::InstallState(named(rest)?)),
        "seed" => Ok(Request::Seed(named(rest)?)),
        "install-tables" => Ok(Request::InstallTables(named(rest)?)),
        "release-turn" => Ok(Request::ReleaseTurn(named(rest)?)),
        "refuse-turn" => Ok(Request::RefuseTurn(named(rest)?)),
        "set-conversation" => Ok(Request::SetConversation(named(rest)?)),
        "keep-save-points" => Ok(Request::KeepSavePoints(named(rest)?)),
        "replay" => Ok(Request::Replay(named(rest)?)),
        "fork" => Ok(Request::Fork(named(rest)?)),
        "end-fork" => Ok(Request::EndFork(named(rest)?)),
        "lay-schema" => Ok(Request::LaySchema(named(rest)?)),
        "read-prompt" => Ok(Request::ReadPrompt(named(rest)?)),
        "list-save-points" => Ok(Request::ListSavePoints(named(rest)?)),
        "gate-request" => Ok(Request::GateKey(named(rest)?)),
        "gate-adopt" => Ok(Request::GateAdopt(named(rest)?)),
        "check-model" => Ok(Request::CheckModel(named(rest)?)),
        "plan-update" if foundation => Ok(Request::PlanUpdate(named(rest)?)),
        _ => Err(LifecycleRefusal::Malformed),
    }
}

/// Whether this invocation holds root. **Authorization is the kernel's**: the
/// operator is the party it already admitted, so no predicate, no allow set,
/// and no deny set exist here.
pub fn running_as_root() -> bool {
    nix::unistd::getuid().is_root()
}

/// One `lifecycle-answer` in the floor's internally tagged rendering.
pub fn render_answer(answer: &LifecycleAnswer) -> String {
    serde_json::to_string(answer).expect("the floor's wire types render")
}

/// One `lifecycle-refusal` in the same rendering. The discriminant between the
/// two is the tag itself, the case sets being disjoint at the floor, so a
/// consumer keys on the tag and needs no wrapper.
pub fn render_refusal(refusal: &LifecycleRefusal) -> String {
    serde_json::to_string(refusal).expect("the floor's wire types render")
}

/// The paired serving projection carries FailedRun without altering the legacy
/// command dispatcher before the qualified cutover.
#[allow(dead_code)]
pub(crate) fn render_serving_refusal(
    refusal: &weaver_types::state_flow::capture::CaptureRefusal,
) -> String {
    serde_json::to_string(refusal).expect("the floor's serving refusal renders")
}

/// Whether a descriptor carries close-on-exec, for the walks that assert it.
// #118: a test-only hook, kept beside the production code it observes.
#[cfg(test)]
pub fn is_close_on_exec(fd: std::os::fd::BorrowedFd<'_>) -> bool {
    use std::os::fd::AsRawFd;
    // SAFETY: F_GETFD on a descriptor the caller owns.
    let flags = unsafe { nix::libc::fcntl(fd.as_raw_fd(), nix::libc::F_GETFD) };
    flags >= 0 && (flags & nix::libc::FD_CLOEXEC) != 0
}

#[cfg(test)]
mod tests;
