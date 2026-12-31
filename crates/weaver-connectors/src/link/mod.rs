//! The connectors' own modules, beside the language they share with the server.

pub use weaver_link::link::{admin_service, dir_at, frames, names, pair_code, replay, tls};

pub mod admin_con;
pub mod admin_log;
pub mod box_commands;
pub mod box_line;
pub mod client;
pub mod entries;
pub mod feed;
pub mod feed_door;
pub mod gate_con;
pub mod key_config;
pub mod pair_client;
pub mod relay;
pub mod replay_parts;
pub mod schema_lay;
pub mod service_invoker;
pub mod setup_pull;
pub mod transfer_box;
pub mod verified;

#[cfg(test)]
mod admin_con_keep_tests;
#[cfg(test)]
mod admin_con_replay_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod admin_con_rig;
#[cfg(test)]
mod admin_con_side_tests;
#[cfg(test)]
mod admin_con_tests;
#[cfg(test)]
mod admin_log_tests;
#[cfg(test)]
mod admin_service_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod box_rig;
#[cfg(test)]
mod client_tests;
#[cfg(test)]
mod dir_at_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod fake_feed;
#[cfg(any(test, feature = "stand-ins"))]
pub mod fake_relay;
#[cfg(any(test, feature = "stand-ins"))]
pub mod fake_server;
#[cfg(any(test, feature = "stand-ins"))]
pub mod fake_service;
#[cfg(any(test, feature = "stand-ins"))]
pub mod feed_rig;
#[cfg(test)]
mod feed_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod gate_con_rig;
#[cfg(test)]
mod key_config_tests;
#[cfg(test)]
mod service_check_tests;
#[cfg(test)]
mod service_hold_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod service_invoker_rig;
#[cfg(test)]
mod service_invoker_tests;
#[cfg(test)]
mod service_keep_tests;
#[cfg(test)]
mod service_named_tests;
#[cfg(test)]
mod service_prompt_tests;
#[cfg(test)]
mod service_replay_tests;
#[cfg(test)]
mod service_seed_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod service_transcript;
#[cfg(test)]
mod service_transcript_tests;
#[cfg(any(test, feature = "stand-ins"))]
pub mod tests;
#[cfg(test)]
mod trust_tests;
