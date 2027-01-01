//! **gate-con and admin-con**, the two programs that stand on an agent's
//! appliance (Weaver Web's Spec, sections 7 and 8): each dials Weaver Web over
//! mutual TLS, and each speaks with the agent through one door alone. The
//! language of the link is `weaver-link`'s.

pub mod link;
pub(crate) use weaver_link::{adapters, hugging_face, journal};
#[cfg(any(test, feature = "stand-ins"))]
pub(crate) use weaver_link::{schema_file, state_value, test_dir};
#[cfg(test)]
pub(crate) use weaver_link::{test_log, traceview};
