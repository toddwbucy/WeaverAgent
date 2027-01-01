use std::collections::BTreeSet;

use super::*;

/// The groups this process holds, as the kernel reports them for a socket it
/// opens: the effective gid and the supplementary list, each once, ascending.
fn held() -> Vec<u32> {
    let mut groups: BTreeSet<u32> = nix::unistd::getgroups()
        .expect("getgroups")
        .into_iter()
        .map(|group| group.as_raw())
        .collect();
    groups.insert(nix::unistd::getegid().as_raw());
    groups.into_iter().collect()
}

/// A group this process holds that is not its primary one. **An account
/// holding none fails the test that needs one, loudly** (the planning seat's
/// review of #829): a pass there would report the supplementary read as
/// watched where it was not exercised, so the suite is run from an account
/// holding at least one supplementary group, as the gate's own account does.
fn a_supplementary_group(test: &str) -> u32 {
    let primary = nix::unistd::getegid().as_raw();
    held()
        .into_iter()
        .find(|group| *group != primary)
        .unwrap_or_else(|| {
            panic!(
                "{test}: this account holds no supplementary group, so the read is not exercised; run the suite from an account holding one"
            )
        })
}

/// **The groups are the kernel's: the primary gid and every supplementary
/// group, each once, ascending**, per `weaver-gate-Spec` section 3. The pair's
/// far end is this process, so what the read reports is what this process
/// holds. Perturbation: build `groups` from the primary gid alone, skipping
/// `SO_PEERGROUPS`, and this fails.
#[test]
fn the_groups_are_the_primary_and_the_supplementary_ones() {
    let (near, _far) = UnixStream::pair().expect("pair");
    let peer = peer_identity(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the credential reads");
    assert_eq!(peer.groups, held());
    assert!(
        peer.groups.contains(&peer.gid),
        "the primary gid is among them"
    );
    let group = a_supplementary_group("the_groups_are_the_primary_and_the_supplementary_ones");
    assert!(peer.groups.contains(&group), "the supplementary group read");
}

/// **The callers that the agent's own settings name decide who may dial**, per
/// `weaver-gate-Spec` section 3: the peer the kernel names is admitted where
/// the access rule names its uid, and refused where the rule names another uid,
/// names nobody, or denies it beside admitting it. Perturbation: admit a peer
/// that the rule does not name, or judge the grants before the denial, and
/// this fails.
#[test]
fn a_caller_the_access_rule_does_not_name_is_refused() {
    let (near, _far) = UnixStream::pair().expect("pair");
    let peer = peer_identity(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the credential reads");
    let rule = |allowed: &[u32], denied: &[u32]| AccessRule {
        allowed_uids: allowed.iter().copied().collect(),
        allowed_gids: BTreeSet::new(),
        denied_uids: denied.iter().copied().collect(),
    };
    let another = peer.uid + 1;
    assert_eq!(judged(&peer, &rule(&[peer.uid], &[])), Some(vec![]));
    assert_eq!(judged(&peer, &rule(&[another], &[])), None, "another uid");
    assert_eq!(judged(&peer, &rule(&[], &[])), None, "nobody");
    assert_eq!(
        judged(&peer, &rule(&[peer.uid], &[peer.uid])),
        None,
        "denied beside admitted"
    );
}

/// **A group rule admits a peer holding the gid as a supplementary group**,
/// and refuses one that holds no gid the rule names, per `weaver-gate-Spec`
/// section 3 and `weaver-types-Spec` section 3. Perturbation: read no
/// supplementary group at accept and the first assertion fails.
#[test]
fn a_group_rule_admits_a_peer_holding_the_gid_as_a_supplementary_group() {
    let group = a_supplementary_group(
        "a_group_rule_admits_a_peer_holding_the_gid_as_a_supplementary_group",
    );
    let (near, _far) = UnixStream::pair().expect("pair");
    let peer = peer_identity(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the credential reads");
    let rule = |gid: u32| AccessRule {
        allowed_uids: BTreeSet::new(),
        allowed_gids: BTreeSet::from([gid]),
        denied_uids: BTreeSet::new(),
    };
    assert!(authorized(&peer, &rule(group)), "admitted on group {group}");
    let unheld = (1..u32::MAX)
        .find(|gid| !peer.groups.contains(gid))
        .expect("a gid not held");
    assert!(
        !authorized(&peer, &rule(unheld)),
        "refused on group {unheld}"
    );
}

/// **A buffer too small is read once more at the length the kernel names**,
/// per `weaver-gate-Spec` section 3: a first buffer of one group answers
/// `ERANGE` where the peer holds two or more, and the retry reads them all.
/// Perturbation: drop the retry and the short read answers `None`.
#[test]
fn a_buffer_too_small_is_read_once_more_at_the_length_needed() {
    let (near, _far) = UnixStream::pair().expect("pair");
    let whole = peer_groups(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the groups read");
    assert!(
        whole.len() >= 2,
        "a_buffer_too_small_is_read_once_more_at_the_length_needed: this account holds fewer than two groups, so a buffer of one does not overflow; run the suite from an account holding two or more"
    );
    assert_eq!(peer_groups(&near, 1, NGROUPS_MAX), Some(whole));
}

/// **A length past the cap is a failed read**, per `weaver-gate-Spec`
/// section 3, so a peer holding more groups than the cap is refused rather
/// than judged on part of them. Perturbation: drop the cap's comparison and
/// the read answers the whole list.
#[test]
fn a_length_past_the_cap_is_a_failed_read() {
    let (near, _far) = UnixStream::pair().expect("pair");
    let whole = peer_groups(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the groups read");
    assert!(
        whole.len() >= 2,
        "a_length_past_the_cap_is_a_failed_read: this account holds fewer than two groups, so a buffer of one does not overflow; run the suite from an account holding two or more"
    );
    assert_eq!(peer_groups(&near, 1, whole.len() - 1), None);
    assert_eq!(peer_groups(&near, 1, whole.len()), Some(whole));
}

/// **A groups read that fails refuses the peer**: the credential reads, but
/// with the groups past the cap the identity is `None`, which the accept
/// refuses by closure, per `weaver-gate-Spec` section 3. Perturbation: take
/// the credential with no groups where their read fails and this fails.
#[test]
fn a_failed_groups_read_gives_no_identity() {
    let (near, _far) = UnixStream::pair().expect("pair");
    let whole = peer_groups(&near, GROUPS_FIRST, NGROUPS_MAX).expect("the groups read");
    assert!(
        whole.len() >= 2,
        "a_failed_groups_read_gives_no_identity: this account holds fewer than two groups, so a buffer of one does not overflow; run the suite from an account holding two or more"
    );
    assert!(peer_identity(&near, GROUPS_FIRST, NGROUPS_MAX).is_some());
    assert_eq!(peer_identity(&near, 1, 1), None);
}

/// **The primary gid is among the groups even where the kernel's list omits
/// it**, as it does for a process that dropped its supplementary groups, and
/// each group stands once, ascending. Perturbation: leave the primary gid out
/// and the first assertion fails; collect without the set and the second does.
#[test]
fn the_primary_gid_is_among_the_groups_each_once_ascending() {
    assert_eq!(identity_groups(7, Vec::new()), vec![7]);
    assert_eq!(identity_groups(7, vec![9, 3, 7, 3]), vec![3, 7, 9]);
}

/// **The accept's judgment and the frame's groups come from one identity**,
/// per `weaver-gate-Spec` sections 3 and 4: a refused peer yields nothing, an
/// admitted one yields its groups the rule names, ascending, and none it does
/// not name, so a peer holding many groups carries no more than the rule's
/// gids. Perturbation: return the peer's `groups` whole and the first
/// assertion fails; return some groups for a refused peer and the last fails.
#[test]
fn an_admitted_peer_carries_the_groups_the_rule_names() {
    let rule = AccessRule {
        allowed_uids: BTreeSet::new(),
        allowed_gids: BTreeSet::from([5, 900, 77]),
        denied_uids: BTreeSet::from([1701]),
    };
    let peer = |uid: u32| PeerIdentity {
        uid,
        gid: 900,
        pid: 1,
        groups: vec![4, 5, 10, 900, 2000],
    };
    assert_eq!(judged(&peer(1000), &rule), Some(vec![5, 900]));
    assert_eq!(judged(&peer(1701), &rule), None, "the denied uid");
}
