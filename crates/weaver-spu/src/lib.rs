//! conforms: spu-one-binary
//! conforms: spu-two-floor-links-types-without-config
//! conforms: spu-fork-pins-resolve-as-pinned
//! conforms: spu-cudarc-caret-pinned
//! conforms: spu-no-runtime-no-logging-no-http
//! conforms: spu-two-feature-gates
//!
//! The organ that holds the model, per `weaver-spu-Spec`.
//!
//! Binaries forked and exec'd by the harness during the enter fan-out. This
//! lib target is not an API for a consumer: nothing links this crate, the seam
//! being a socket rather than a link. It exists so that the Spec's doctest
//! instruments execute, which they cannot do under a bin-only crate.

pub mod artifact;
pub mod channel;
pub mod decoder;
pub mod devices;
pub mod division;
pub mod emission;
pub mod family;
/// The device queries the admission judgment reads. Compiled only under the
/// `cuda` feature, because it is the one module that requires a driver.
#[cfg(feature = "cuda")]
pub mod gpu;
pub mod lora;
pub mod measurement;
pub mod readout;
pub mod residency;
pub mod room;
pub mod sampling;

#[cfg(test)]
mod scratch;

// One copy of shared helpers per unit-test binary, including isolated children.
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod test_common;
#[cfg(feature = "cuda")]
mod tokenizer;
