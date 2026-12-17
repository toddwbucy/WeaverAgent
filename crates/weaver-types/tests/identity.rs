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
/// per `weaver-types-Spec` section 3 (from the loop seam's version 6): a peer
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

/// **Every line the trace stream adds is one fixed shape**, per
/// `weaver-types-Spec` section 3.1: an object whose one member is
/// `trace_stream`, holding the case externally tagged, exactly the three lines
/// the Spec publishes. Perturbation: serialize a bare `TraceControl` in place
/// of the `TraceLine` and the header renders `{"header":...}`, which no reader
/// built from the published lines parses.
#[test]
fn the_trace_stream_lines_are_the_published_shape() {
    use weaver_types::{TraceControl, TraceHeader, TraceLine};
    let line = |control| {
        serde_json::to_string(&TraceLine {
            trace_stream: control,
        })
        .unwrap()
    };
    assert_eq!(
        line(TraceControl::Header(TraceHeader {
            device: 2049,
            inode: 77,
            length: 4096,
            birth_ns: Some(1_759_500_000_123_456_789),
        })),
        r#"{"trace_stream":{"header":{"device":2049,"inode":77,"length":4096,"birth_ns":1759500000123456789}}}"#
    );
    assert_eq!(
        line(TraceControl::Heartbeat { wall_ms: 5 }),
        r#"{"trace_stream":{"heartbeat":{"wall_ms":5}}}"#
    );
    assert_eq!(
        line(TraceControl::Truncated { size: 9 }),
        r#"{"trace_stream":{"truncated":{"size":9}}}"#
    );
    assert_eq!(
        line(TraceControl::Header(TraceHeader {
            device: 2049,
            inode: 77,
            length: 0,
            birth_ns: None,
        })),
        r#"{"trace_stream":{"header":{"device":2049,"inode":77,"length":0}}}"#,
        "an unreported birth time is absent, never zero, and an empty file's length is 0"
    );
    // **The length is required and round-trips** (#88): a header without it
    // does not parse, so a reader never takes an absent boundary for zero.
    let header: TraceLine = serde_json::from_str(
        r#"{"trace_stream":{"header":{"device":2049,"inode":77,"length":4096,"birth_ns":5}}}"#,
    )
    .unwrap();
    assert_eq!(
        header.trace_stream,
        TraceControl::Header(TraceHeader {
            device: 2049,
            inode: 77,
            length: 4096,
            birth_ns: Some(5),
        })
    );
    assert!(
        serde_json::from_str::<TraceLine>(
            r#"{"trace_stream":{"header":{"device":2049,"inode":77}}}"#
        )
        .is_err(),
        "a header without its length is refused"
    );
    let back: TraceLine =
        serde_json::from_str(r#"{"trace_stream":{"heartbeat":{"wall_ms":5}}}"#).unwrap();
    assert_eq!(back.trace_stream, TraceControl::Heartbeat { wall_ms: 5 });
}

/// **The request is offset and prior digest, the digest absent at offset
/// zero, and nothing else**, per the same section. Perturbation: drop
/// `deny_unknown_fields` from `TraceRequest` and the request carrying an extra
/// member parses, so a reader's misspelling would read as a fresh start.
#[test]
fn the_trace_request_admits_its_two_members_only() {
    use weaver_types::TraceRequest;
    let first: TraceRequest = serde_json::from_str(r#"{"offset":0}"#).unwrap();
    assert_eq!(first.prior_digest, None);
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        r#"{"offset":0}"#,
        "an absent digest is absent, never null"
    );
    assert!(
        serde_json::from_str::<TraceRequest>(r#"{"offset":10,"prior_digst":"ab"}"#).is_err(),
        "an unknown member refuses"
    );
}

/// **The boundary file names one trace reader and refuses an unknown key**,
/// per `weaver-types-Spec` section 3.1, read in its kebab-case spelling.
/// Perturbation: drop `deny_unknown_fields` from `BoundaryFile` and a file
/// still carrying the retired lifecycle half parses as if it were current.
#[test]
fn the_boundary_file_holds_one_reader_and_no_other_key() {
    use weaver_types::BoundaryFile;
    let file: BoundaryFile = serde_json::from_str(r#"{"trace-reader":"weaver-admin"}"#).unwrap();
    assert_eq!(file.trace_reader, "weaver-admin");
    assert!(
        serde_json::from_str::<BoundaryFile>(
            r#"{"trace-reader":"weaver-admin","roles":{"operator":["load"]}}"#
        )
        .is_err(),
        "the retired lifecycle half refuses"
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
