//! Paired Diagnostic management over the existing replay lifecycle: one
//! management request as the setup reads it, admitted or refused.
use super::*;

// The size skew is the raise's two grants inside the envelope. One is read at a
// time and none is held in number, so a box would buy nothing measurable.
#[allow(clippy::large_enum_variant)]
pub(crate) enum DiagnosticRequest {
    Ordinary(OrganEnvelope),
    Refused {
        exchange: weaver_types::ExchangeId,
        reason: weaver_types::LifecycleRefusal,
    },
}
