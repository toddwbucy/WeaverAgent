//! conforms: harness-one-constructor
//! conforms: harness-path-shapes-pinned-by-doctest
//! conforms: harness-outcome-one-case
//! conforms: harness-descriptors-owned-types
//! conforms: harness-loop-mints-no-port
//! conforms: harness-no-runtime-no-logging-no-http
//!
//! The hub: loop 0, the channels and their custody, trace authorship, prompt
//! assembly's deterministic floor, and loop 1's seat.
//!
//! The doctests below are the compile-time instruments of
//! `weaver-coordinator-Spec` section 8.
//!
//! Descriptors are owned types end to end
//! (`harness-descriptors-owned-types`): a handle that escapes its owner is a
//! move the borrow checker sees, not an integer copied silently. `listen`
//! consumes the listener it is handed, so this compiles:
//!
//! ```
//! use weaver_coordinator::{
//!     AdoptionFault, CoordinationListener, Coordinator, OrganBinaries, OrganParameters,
//! };
//! fn shape(listener: CoordinationListener, organs: OrganBinaries) {
//!     let _served: Result<Coordinator, AdoptionFault> =
//!         Coordinator::listen(listener, organs, OrganParameters::default());
//! }
//! ```
//!
//! ...and reusing the moved descriptor does not:
//!
//! ```compile_fail,E0382
//! use weaver_coordinator::{CoordinationListener, Coordinator, OrganBinaries, OrganParameters};
//! fn f(listener: CoordinationListener, organs: OrganBinaries) {
//!     let _ = Coordinator::listen(listener, organs, OrganParameters::default());
//!     let _again = listener;
//! }
//! ```
//!
//! One constructor (`harness-one-constructor`): the fields are private and no
//! second path exists, so a struct literal fails to compile.
//!
//! ```compile_fail
//! let _ = weaver_coordinator::Coordinator { coordination: todo!(), organs: todo!() };
//! ```
//!
//! No path-taking surface (`harness-path-shapes-pinned-by-doctest`): the three
//! named shapes each fail to compile where the channel takes owned
//! descriptors. The general prohibition stays review's - these three reach the
//! shapes they name and not the open set of every way a path becomes a call
//! argument. **Each names its error code**, so one that fails for another
//! reason, a name that no longer stands among them, is a failure.
//!
//! ```compile_fail,E0308
//! use weaver_coordinator::{Coordinator, OrganBinaries, OrganParameters};
//! fn f(organs: OrganBinaries) {
//!     let path = "/run/weaver/alpha/coordination.sock";
//!     let _ = Coordinator::listen(path, organs, OrganParameters::default());
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use weaver_coordinator::{Coordinator, OrganBinaries, OrganParameters};
//! fn f(path: String, organs: OrganBinaries) {
//!     let _ = Coordinator::listen(path, organs, OrganParameters::default());
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use weaver_coordinator::{Coordinator, OrganBinaries, OrganParameters};
//! fn f(path: std::path::PathBuf, organs: OrganBinaries) {
//!     let _ = Coordinator::listen(path, organs, OrganParameters::default());
//! }
//! ```
//!
//! The outcome enum is exhaustive (`harness-outcome-one-case`), so a second
//! case reaches every caller loudly:
//!
//! ```
//! use weaver_coordinator::Outcome;
//! fn name(outcome: Outcome) -> &'static str {
//!     match outcome {
//!         Outcome::Left => "left",
//!     }
//! }
//! ```
//!
//! A loop mints no port (`harness-loop-mints-no-port`): `Ports` has private
//! fields and no reachable constructor, so a builder's loop composes the
//! granted surface or does not compile.
//!
//! ```compile_fail,E0624
//! // `grant` is crate-private (E0624), so a builder's loop cannot name it.
//! let _ = weaver_coordinator::Ports::grant;
//! ```
//!
//! The channel state's three positions and the floor's exhaustive wire enums
//! together make every out-of-order directive reach a match arm rather than a
//! flag check, which `serve` holds structurally.

mod assembly;
mod authorship;
mod channel;
mod contexts;
mod ending;
mod engine;
mod failure;
mod files_list;
mod filtered;
mod flow;
mod lifecycle;
mod lifecycle_table;
mod loop_arm;
mod loop_relay;
mod open_evidence;
mod record;
mod replay;
mod seat;
mod spawn;
mod state;
mod state_change;
mod tools;
mod tools_cgroup;

pub use assembly::{Prompt, assemble};
pub use authorship::{Author, licensed};
pub use channel::{
    ChildEnd, CoordinationListener, DecodeChannel, FIRST_ORGAN_DESCRIPTOR, OrganChannel,
    RUN_LOCK_DESCRIPTOR, bind_coordination, keep_close_on_exec, keep_start_step_descriptors,
    place_child_ends,
};
pub use engine::{
    Consulted, Decoded, Delivered, Generated, Halt, LoopWait, PassEnd, Ports, StepSampling,
    TurnError, TurnOutcome,
};
pub use failure::{AdoptionFault, ChannelFault, Outcome, UnlicensedMessage};
pub use lifecycle::{Coordinator, OrganBinaries, OrganParameters};
pub use loop_arm::{LoopArm, LoopLaunch, StartRefused};
pub use loop_relay::{HelloRefused, LOOP_VERSION, LoopRelay};
pub use record::{Record, RecordFailure};
pub use seat::Seat;
pub use spawn::fork_organ;
pub use state::{
    AnswerOrigin, FILTER_OUTCOME_BOUND, FilteredAnswer, QueryAnswer, ReadAnswer, Recalled,
    ReplayAnswer, RunShape, SessionShape, StateSeam, filtered_ask,
};
pub use state_change::{Changed, StateChanged};
pub use tools::ToolResult;
pub use weaver_trace::LoopIdentity;

/// A path under the temp directory for this crate's unit tests, removed when
/// the test ends, pass or fail: the guard drops on the unwind a failed
/// assertion takes as on a clean return, so no run leaves a socket, a sink or
/// a directory behind (#690 item C2.9).
#[cfg(test)]
mod scratch;

#[cfg(test)]
mod sink_mirror;

#[cfg(test)]
mod test_child;
