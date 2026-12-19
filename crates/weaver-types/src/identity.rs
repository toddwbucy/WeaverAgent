//! conforms: types-one-policy-function
//! conforms: types-denial-precedes-permission
//!
//! Peer identity and the authorization predicate, per `weaver-types-Spec`
//! section 3: the identity type, the rule it is judged against, and the one
//! policy function, drawn by the seams that admit an outside principal, two today
//! and a third chartered by the egress ruling of 2026-08-07 whose contract is not
//! written. One
//! shared definition is the only way separate processes provably enforce the
//! same rule, and this crate holds one policy function and gains no second,
//! which is charter enforcement read at review.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What the kernel reports about a connecting peer, via `SO_PEERCRED` and
/// `SO_PEERGROUPS`.
///
/// Derives `Serialize` and deliberately not `Deserialize`: the kernel supplies
/// it and the peer never asserts it, and a derived `Deserialize` is the
/// machinery for constructing one from bytes that arrived over a socket, one
/// careless call from the substitution `SO_PEERCRED` exists to prevent.
/// Serialization stays, because a refusal that names the peer it refused is
/// worth recording. The absence is pinned by a compile-fail doctest at the
/// crate root.
///
/// `pid` is carried and is never the basis of a decision: `SO_PEERCRED`
/// reports it, so dropping it would be lying by omission, and it is unsound as
/// an authorization input because a pid is reused. It exists for the record and
/// for a diagnostic, and the predicate ignores it.
///
/// `groups` is the primary `gid` together with the supplementary groups
/// `SO_PEERGROUPS` reads on the accepted connection, each once, in ascending
/// order, so it is never empty (`weaver-types-Spec` section 3). The predicate matches a group grant against it, so a
/// peer is admitted on a group it holds whether that group is its primary one
/// or not.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PeerIdentity {
    pub uid: u32,
    pub gid: u32,
    pub pid: i32,
    pub groups: Vec<u32>,
}

/// The rule a peer is judged against, one shared shape rather than one each
/// consumer invents.
///
/// The three sets are what the consumers need and no more: the gate admits
/// front-end principals by uid or group on its world-opened seam, the operator
/// surface admits by group membership, and both exclude the agent uid. The gate's
/// agent-opened seam is a third consumer and needs no fourth set: it admits
/// registered tools by the same uid and group sets and excludes the agent uid by
/// the same denial. What it needs beyond this rule is proof that a uid is the
/// registered tool rather than a squatter, which is the tool-seam contract's and
/// is not a shape this type carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct AccessRule {
    pub allowed_uids: BTreeSet<u32>,
    pub allowed_gids: BTreeSet<u32>,
    pub denied_uids: BTreeSet<u32>,
}

/// The one policy function: a free function over data that reaches nothing.
///
/// No file, no environment, no clock, no global. Where the rule comes from,
/// how a failure is handled, and what happens on refusal live in the consuming
/// crates.
///
/// Denial wins over permission, and the ordering is the security property: a
/// peer in `denied_uids` is refused whatever the allow sets say, so a broad
/// group grant cannot readmit the one principal the boundary exists to keep
/// out.
///
/// A group grant admits a peer that holds the group among its `groups`, its
/// primary group or a supplementary one, per `weaver-types-Spec` section 3.
pub fn authorized(peer: &PeerIdentity, against: &AccessRule) -> bool {
    if against.denied_uids.contains(&peer.uid) {
        return false;
    }
    against.allowed_uids.contains(&peer.uid)
        || peer
            .groups
            .iter()
            .any(|group| against.allowed_gids.contains(group))
}

/// **At most 16 `group` routes**, on the operator's ruling of 2026-12-17
/// (`state-management-spec-15` VB-ROUTE): the laying and the load refuse a
/// `routes` table holding more, so a frame's `dialer_groups` holds at most
/// this many gids and the gate's line bound is the envelope's exact capacity
/// with the member at its widest (`weaver-gate-Spec` section 4).
pub const GROUP_ROUTES_BOUND: usize = 16;

/// **The dialer's groups a frame carries**: those of the peer's `groups`
/// that the rule's `allowed_gids` name, in the peer's order, which is
/// ascending and each once, per `weaver-types-Spec` section 3. The gate
/// admits on the same `groups`, so a peer admitted by a group always carries
/// it, and the member is bounded by the rule's gids whatever the peer holds.
pub fn dialer_groups(peer: &PeerIdentity, against: &AccessRule) -> Vec<u32> {
    peer.groups
        .iter()
        .copied()
        .filter(|group| against.allowed_gids.contains(group))
        .collect()
}

/// Who asked for a change, per `weaver-types-Spec` section 3.1: the uid sudo
/// reports, or 0 at a root shell, read by admin and never from the caller.
/// It rides the enter, the leave and the stop, and the harness records it on
/// the event each one authors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cause {
    pub uid: u32,
}
