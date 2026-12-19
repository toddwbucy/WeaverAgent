//! conforms: types-denial-precedes-permission
//!
//! The denial-precedence test of `weaver-types-Spec` section 3, derived from the
//! threat walk: the adversary is a process on the host that is not a front-end
//! principal, and admission rests on identity rather than reachability.

use std::collections::BTreeSet;

use weaver_types::{AccessRule, PeerIdentity, authorized, dialer_groups};

fn rule(allowed_uids: &[u32], allowed_gids: &[u32], denied_uids: &[u32]) -> AccessRule {
    AccessRule {
        allowed_uids: BTreeSet::from_iter(allowed_uids.iter().copied()),
        allowed_gids: BTreeSet::from_iter(allowed_gids.iter().copied()),
        denied_uids: BTreeSet::from_iter(denied_uids.iter().copied()),
    }
}

/// `authorized` returns false for a peer whose uid is the agent's against a
/// rule whose allow sets include the agent's group.
///
/// Perturbation: reorder the predicate so permission is evaluated first and
/// this returns true - the agent's group membership readmits the one principal
/// the boundary exists to keep out. Watched to fail under exactly that
/// reordering.
#[test]
fn denial_precedes_permission() {
    let agent = PeerIdentity {
        uid: 1701,
        gid: 900,
        pid: 4242,
        groups: vec![900],
    };
    let boundary = rule(&[], &[900], &[1701]);
    assert!(!authorized(&agent, &boundary));

    let front_end = PeerIdentity {
        uid: 1000,
        gid: 900,
        pid: 5555,
        groups: vec![900],
    };
    assert!(authorized(&front_end, &boundary));
}

/// **A group grant admits a peer holding the group as a supplementary group**,
/// per `weaver-types-Spec` section 3: a peer
/// whose primary group the rule does not name is admitted on another group it
/// holds, and a peer holding no named group is refused. Perturbation: match
/// the grant against `gid` alone and the first assertion fails.
#[test]
fn a_group_grant_admits_a_supplementary_group() {
    let boundary = rule(&[], &[900], &[]);
    let member = PeerIdentity {
        uid: 1000,
        gid: 1000,
        pid: 1,
        groups: vec![10, 900, 1000],
    };
    assert!(
        authorized(&member, &boundary),
        "900 is held, not as primary"
    );
    let outsider = PeerIdentity {
        uid: 1001,
        gid: 1001,
        pid: 1,
        groups: vec![10, 1001],
    };
    assert!(!authorized(&outsider, &boundary), "no named group is held");
}

/// **Denial wins over a supplementary group too**: the agent's uid holding a
/// granted group as a supplementary one is refused. Perturbation: test the
/// grants before the denial and this fails.
#[test]
fn denial_precedes_a_supplementary_group() {
    let boundary = rule(&[], &[900], &[1701]);
    let agent = PeerIdentity {
        uid: 1701,
        gid: 1701,
        pid: 1,
        groups: vec![900, 1701],
    };
    assert!(!authorized(&agent, &boundary));
}

/// Admission is by uid or by group, and a peer in neither is refused.
#[test]
fn unlisted_peer_is_refused() {
    let boundary = rule(&[1000], &[], &[]);
    assert!(authorized(
        &PeerIdentity {
            uid: 1000,
            gid: 1,
            pid: 1,
            groups: vec![1],
        },
        &boundary
    ));
    assert!(!authorized(
        &PeerIdentity {
            uid: 1001,
            gid: 1,
            pid: 1,
            groups: vec![1],
        },
        &boundary
    ));
}

/// The pid never enters the decision: two peers differing only by pid judge
/// identically, because a pid is reused and is unsound as an authorization
/// input.
#[test]
fn pid_is_never_the_basis_of_a_decision() {
    let boundary = rule(&[1000], &[], &[]);
    let first = PeerIdentity {
        uid: 1000,
        gid: 1,
        pid: 10,
        groups: vec![1],
    };
    let second = PeerIdentity {
        uid: 1000,
        gid: 1,
        pid: 20,
        groups: vec![1],
    };
    assert_eq!(
        authorized(&first, &boundary),
        authorized(&second, &boundary)
    );
}

/// **A frame's groups are the peer's groups that the rule names**, per
/// `weaver-types-Spec` section 3: ascending, each once, the primary gid among
/// them where the rule names it, and none the rule does not name, so a peer
/// holding many groups carries no more than the rule's gids. A peer admitted
/// by uid alone carries none. Perturbation: return the peer's `groups` whole
/// and the first assertion fails; draw from the rule's gids and the second
/// fails.
#[test]
fn a_frames_groups_are_the_peers_groups_the_rule_names() {
    let boundary = rule(&[1000], &[5, 900, 1000, 4_000_000], &[]);
    let peer = PeerIdentity {
        uid: 1000,
        gid: 1000,
        pid: 1,
        groups: vec![4, 5, 10, 900, 1000, 2000],
    };
    assert_eq!(dialer_groups(&peer, &boundary), vec![5, 900, 1000]);
    let by_uid = PeerIdentity {
        uid: 1000,
        gid: 7,
        pid: 1,
        groups: vec![7, 8],
    };
    assert!(authorized(&by_uid, &boundary));
    assert_eq!(dialer_groups(&by_uid, &boundary), Vec::<u32>::new());
}
