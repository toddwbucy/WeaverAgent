//! An entered run's management read, behind the record latch.
use super::*;

/// One management envelope read on an entered run's connection. The caller's
/// record latch is read first, so a latched record reads nothing and answers
/// nothing, as it gates ordinary lifecycle dispatch.
pub(crate) fn receive_entered(
    connection: &OrganChannel,
    record_failed: bool,
) -> Result<OrganEnvelope, ChannelFault> {
    if record_failed {
        return Err(ChannelFault::Closed);
    }
    connection.recv()
}
