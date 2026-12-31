//! `weaver-shell-con`: the gate's first registered tool, which runs the agent's
//! Python, and its shell's commands where `bash` is elected, and writes the
//! agent's files under its own account, on the seam
//! `weaver-gate-shell-con-contract` states. `weaver-shell-con-PRD` is the charter
//! and `weaver-shell-con-Spec` the representation.

pub mod base64;
pub mod cgroup;
pub mod config;
pub mod confine;
pub mod empty;
pub mod files;
pub mod fit;
pub mod layout;
pub mod lines;
pub mod list;
pub mod picture;
pub mod report;
pub mod run;
#[cfg(test)]
mod scratch;
pub mod selinux;
pub mod serve;
pub mod start;
pub mod store;
pub mod tree;
pub mod vector;
mod walk;
pub mod write;
