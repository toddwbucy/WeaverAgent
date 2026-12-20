//! `weaver-runner`: the gate's first registered tool, which runs the agent's
//! Python and writes the agent's files under its own account, on the seam
//! `weaver-gate-runner-contract` states. `weaver-runner-PRD` is the charter
//! and `weaver-runner-Spec` the representation.

pub mod base64;
pub mod cgroup;
pub mod confine;
pub mod empty;
pub mod layout;
pub mod lines;
pub mod run;
#[cfg(test)]
mod scratch;
pub mod serve;
pub mod start;
pub mod tree;
pub mod vector;
pub mod write;
