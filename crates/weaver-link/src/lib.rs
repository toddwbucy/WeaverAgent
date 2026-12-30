//! **The language both ends of the link speak** (Weaver Web's Spec, section
//! 8): the frames, the grammar of the weaver-admin service's lines, the names
//! and the TLS pieces both ends check by, the model cache's layout, the state's
//! values and the schema file's grammar. Weaver Web's server and the two
//! connectors read one copy of each. Nothing here opens a connection, and
//! nothing here is the server's alone.

pub mod adapters;
pub mod declaration;
#[cfg(any(test, feature = "stand-ins"))]
pub mod examples;
pub mod hugging_face;
pub mod journal;
pub mod link;
pub mod schema_file;
pub mod state_value;
#[cfg(any(test, feature = "stand-ins"))]
pub mod test_dir;
#[cfg(any(test, feature = "stand-ins"))]
pub mod test_log;
pub mod traceview;
