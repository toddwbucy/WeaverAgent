//! Paired Diagnostic management over the existing replay lifecycle: one
//! management request as the setup reads it, admitted or refused.
use super::*;

pub(crate) enum DiagnosticRequest {
    Ordinary(OrganEnvelope),
    Refused {
        exchange: weaver_types::ExchangeId,
        reason: weaver_types::LifecycleRefusal,
    },
}
