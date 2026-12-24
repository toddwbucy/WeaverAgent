//! **What the tee carries for the operator's rules**, per `weaver-trace-Spec`
//! section 11 and `state-management-spec-16` TF-CARRY and TF-BOUND: the
//! election's `carried` paths cross in a frame member of their own, under the
//! pair's bound and the frame's, each path left out for size named in
//! `elided`, and `keys` means what it meant.

use super::super::*;
use super::{frame_of, line_of, naming_nothing};

/// An election of `all_kinds` and `keys` carrying `paths` of `kind`.
fn carrying(all_kinds: bool, keys: Vec<ElectedKind>, kind: &str, paths: &[&str]) -> Election {
    Election {
        all_kinds,
        keys,
        carried: vec![ElectedKind {
            kind: kind.into(),
            paths: paths.iter().map(|path| path.to_string()).collect(),
        }],
    }
}

/// The frame of `kind` with `pairs` and the members `rest` after them.
fn frame_with(kind: &str, turn: Option<&str>, pairs: &str, rest: &str) -> String {
    let plain = frame_of(kind, turn, pairs);
    let body = plain.strip_suffix("}\n").expect("a frame");
    format!("{body}{rest}}}\n")
}

/// A JSON string whose raw spelling is `spelled` bytes, quotes included.
fn string_of(spelled: usize) -> String {
    format!("\"{}\"", "x".repeat(spelled - 2))
}

/// What one carried pair adds to a frame, as section 11 measures it: the
/// key's spelling, the colon, the value's raw spelling and one comma.
fn pair_size(key: &str, value: usize) -> usize {
    key.len() + 2 + 1 + value + 1
}

const USER: &str = r#"{"role":"user","content":{"text":"hi","n":1.50},"tag":7}"#;

/// **A carried path crosses in the frame's `carried`, beside `pairs`**, its
/// value the canonical form's bytes, and the election's own pairs are what
/// they were without it. A path the payload does not hold is in neither
/// member, and a line of a kind `carried` does not name holds neither.
///
/// Perturbation: drop the carried pairs from the frame and `carried` is
/// absent.
#[test]
fn a_carried_path_crosses_in_a_member_of_its_own() {
    let line = line_of("message.user", Some("t-1"), USER);
    let keys = vec![ElectedKind {
        kind: "message.user".into(),
        paths: vec!["role".into()],
    }];
    let elected = Election {
        all_kinds: true,
        keys: keys.clone(),
        carried: Vec::new(),
    };
    let plain = frame_of("message.user", Some("t-1"), r#"{"role":"user"}"#);
    assert_eq!(distill(&line, &elected), Some(plain.clone()));

    let election = carrying(
        true,
        keys,
        "message.user",
        &["content.n", "tag", "absent.path"],
    );
    assert_eq!(
        distill(&line, &election),
        Some(frame_with(
            "message.user",
            Some("t-1"),
            r#"{"role":"user"}"#,
            r#","carried":{"content.n":1.50,"tag":7}"#
        ))
    );

    // A kind `carried` does not name crosses as it did.
    let other = carrying(true, Vec::new(), "turn.closed", &["close"]);
    assert_eq!(
        distill(&line, &other),
        Some(frame_of("message.user", Some("t-1"), "{}"))
    );
}

/// **A path `keys` already names crosses in `pairs` alone**, and the rule
/// reads it there, so no value crosses twice.
///
/// Perturbation: drop the check against the pairs and `role` crosses in both
/// members.
#[test]
fn a_path_the_election_names_crosses_in_pairs_alone() {
    let line = line_of("message.user", Some("t-1"), USER);
    let election = carrying(
        false,
        vec![ElectedKind {
            kind: "message.user".into(),
            paths: vec!["role".into()],
        }],
        "message.user",
        &["role", "tag", "tag"],
    );
    assert_eq!(
        distill(&line, &election),
        Some(frame_with(
            "message.user",
            Some("t-1"),
            r#"{"role":"user"}"#,
            r#","carried":{"tag":7}"#
        ))
    );
}

/// **A line of a carried kind crosses whatever `all_kinds` and `keys` say**,
/// since a rule runs on every line of its kind: under an election naming no
/// kind it crosses with its envelope, no pair and its carried pairs, and a
/// kind neither elected nor carried still does not cross.
///
/// Perturbation: leave `carried` out of the crossing test and the line under
/// the election naming nothing is not distilled.
#[test]
fn a_carried_kind_crosses_under_every_election() {
    let line = line_of("message.user", Some("t-1"), USER);
    let election = carrying(false, Vec::new(), "message.user", &["tag"]);
    assert_eq!(
        distill(&line, &election),
        Some(frame_with(
            "message.user",
            Some("t-1"),
            "{}",
            r#","carried":{"tag":7}"#
        ))
    );
    // A rule with no payload path still has its kind cross.
    let bare = carrying(false, Vec::new(), "message.user", &[]);
    assert_eq!(
        distill(&line, &bare),
        Some(frame_of("message.user", Some("t-1"), "{}"))
    );
    let closed = line_of(
        "turn.closed",
        Some("t-1"),
        r#"{"close":"clean","reply":null}"#,
    );
    assert_eq!(distill(&closed, &election), None);
    assert_eq!(distill(&line, &naming_nothing()), None);
}

/// **No carried pair's raw spelling passes 61,440 bytes**: one at the bound
/// crosses, and one a byte past it is left out and named in `elided`, the
/// rest of the frame standing.
///
/// Perturbation: drop the pair's bound and the wide value crosses.
#[test]
fn a_carried_pair_past_its_bound_is_elided_and_named() {
    let bound = crate::event::STATE_WRITE_VALUE_BOUND;
    assert_eq!(bound, 61_440);
    let election = carrying(true, Vec::new(), "message.user", &["wide", "tag"]);
    let at = string_of(bound);
    let line = line_of(
        "message.user",
        Some("t-1"),
        &format!(r#"{{"wide":{at},"tag":7}}"#),
    );
    assert_eq!(
        distill(&line, &election),
        Some(frame_with(
            "message.user",
            Some("t-1"),
            "{}",
            &format!(r#","carried":{{"tag":7,"wide":{at}}}"#)
        ))
    );
    let past = string_of(bound + 1);
    let line = line_of(
        "message.user",
        Some("t-1"),
        &format!(r#"{{"wide":{past},"tag":7}}"#),
    );
    assert_eq!(
        distill(&line, &election),
        Some(frame_with(
            "message.user",
            Some("t-1"),
            "{}",
            r#","carried":{"tag":7},"elided":["wide"]"#
        ))
    );
}

/// **A frame's carried pairs stay within `CARRY_FRAME_BOUND`**, 131,072
/// bytes: pairs that reach the bound exactly all cross, and a pair whose
/// addition would pass it by one byte is left out and named in `elided`. A
/// pair left out stops none after it: a later one that still fits crosses.
///
/// Perturbations: drop the frame's bound and the pair past it crosses; drop
/// the `elided` member and the path left out goes unnamed.
#[test]
fn a_frames_carried_pairs_stay_within_the_frame_bound() {
    assert_eq!(CARRY_FRAME_BOUND, 131_072);
    let wide = crate::event::STATE_WRITE_VALUE_BOUND;
    // What `a` and `b`, each at the pair's bound, leave of the frame's.
    let room = CARRY_FRAME_BOUND - 2 * pair_size("a", wide);
    let payload = |third: usize| {
        format!(
            r#"{{"a":{},"b":{},"c":{},"d":"y"}}"#,
            string_of(wide),
            string_of(wide),
            string_of(third)
        )
    };
    let distilled = |third: usize, order: &[&str]| {
        let election = carrying(true, Vec::new(), "message.user", order);
        distill(
            &line_of("message.user", Some("t-1"), &payload(third)),
            &election,
        )
        .expect("distills")
    };
    let named = format!(r#","d":"y"}},"elided":["c"]}}{}"#, "\n");

    // `c` judged last: it takes what the other three leave, to the byte.
    let fits = room - pair_size("d", 3) - pair_size("c", 0);
    let at = distilled(fits, &["a", "b", "d", "c"]);
    assert!(!at.contains("elided"), "all four fit at the bound");
    let carried = &at[at.find(r#""carried":"#).unwrap() + 10..at.len() - 2];
    assert_eq!(
        carried.len() - 2 + 1,
        CARRY_FRAME_BOUND,
        "the four pairs, each with its comma, measure the bound exactly"
    );
    let past = distilled(fits + 1, &["a", "b", "d", "c"]);
    assert!(
        past.ends_with(&named),
        "a byte past the bound, `c` is left out and named: {}",
        &past[past.len() - 60..]
    );
    assert!(!past.contains(r#""c":"#));

    // `c` judged third and alone past what `a` and `b` leave: it is left
    // out, and `d` after it still crosses.
    let over = room - pair_size("c", 0) + 1;
    let skipped = distilled(over, &["a", "b", "c", "d"]);
    assert!(
        skipped.ends_with(&named),
        "{}",
        &skipped[skipped.len() - 60..]
    );
    assert!(!skipped.contains(r#""c":"#));
}

/// **`turn.path` and `match` carry no payload member, in `carried` as in
/// `keys`**, and neither `save_point` nor `admin.act` crosses for being
/// carried: an election built outside admin's resolution cannot widen what
/// section 11 lets cross.
///
/// Perturbation: let the carried pairs ignore the envelope-only rule and the
/// `match` line carries its `text`.
#[test]
fn carried_widens_no_kind_the_tee_holds_back() {
    let matched = line_of(
        "match",
        Some("t-1"),
        r#"{"state":"no_match","side":"gate_input","at":0,"text":"hi","hop":0,"started_ns":"1"}"#,
    );
    let election = carrying(false, Vec::new(), "match", &["text", "state"]);
    assert_eq!(
        distill(&matched, &election),
        Some(frame_of("match", Some("t-1"), "{}"))
    );
    let held = line_of(
        "turn.path",
        Some("t-1"),
        r#"{"state":"untranslated","tag":3}"#,
    );
    let election = carrying(false, Vec::new(), "turn.path", &["state"]);
    assert_eq!(
        distill(&held, &election),
        Some(frame_of("turn.path", Some("t-1"), "{}"))
    );
    for (kind, payload) in [
        (
            "save_point",
            r#"{"save_point":"ab","run":"r","sequence":3,"turn":1,"name":"ab.save-point"}"#,
        ),
        (
            "admin.act",
            r#"{"act":"0123456789abcdef","verb":"load","uid":1000}"#,
        ),
    ] {
        let election = carrying(true, Vec::new(), kind, &["run", "uid"]);
        assert_eq!(distill(&line_of(kind, None, payload), &election), None);
    }
}

/// **A line that distills whole, and a `turn.started`'s three keys, hold
/// their members as pairs**, so a carried path naming one of them crosses in
/// `pairs` alone, and a dotted path under one crosses in `carried`.
#[test]
fn a_carried_path_reads_the_pairs_a_line_already_holds() {
    let seated = line_of(
        "message.system",
        None,
        r#"{"role":"system","content":"be kind"}"#,
    );
    let election = carrying(false, Vec::new(), "message.system", &["content"]);
    assert_eq!(
        distill(&seated, &election),
        Some(frame_of(
            "message.system",
            None,
            r#"{"content":"be kind","role":"system"}"#
        ))
    );
    let started = line_of(
        "turn.started",
        Some("t-1"),
        r#"{"request":"hi","source":{"dialer":5,"groups":[],"route":0},"loop":"chat"}"#,
    );
    let election = carrying(
        false,
        Vec::new(),
        "turn.started",
        &["loop", "source.dialer", "request"],
    );
    assert_eq!(
        distill(&started, &election),
        Some(frame_with(
            "turn.started",
            Some("t-1"),
            r#"{"loop":"chat","source":{"dialer":5,"groups":[],"route":0}}"#,
            r#","carried":{"request":"hi","source.dialer":5}"#
        ))
    );
}

/// **A `state.filtered` line takes the election like every kind with no rule
/// of its own here** (section 3): its envelope crosses under the default, its
/// payload's paths where the election names them, and it does not cross
/// under an election naming nothing. No rule names it, so nothing carries it.
#[test]
fn a_state_filtered_line_crosses_by_the_election() {
    let line = line_of(
        "state.filtered",
        None,
        r#"{"through":"9","outcomes":[{"n":1,"sequence":"4","rule":"chat_turns","row":7}]}"#,
    );
    assert_eq!(
        distill(&line, &Election::default()),
        Some(frame_of("state.filtered", None, "{}"))
    );
    assert_eq!(distill(&line, &naming_nothing()), None);
    let naming = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "state.filtered".into(),
            paths: vec!["through".into()],
        }],
        carried: Vec::new(),
    };
    assert_eq!(
        distill(&line, &naming),
        Some(frame_of("state.filtered", None, r#"{"through":"9"}"#))
    );
}

/// **The opener carries `carried` beside `keys`**, in the election the
/// custodian parses by these names, empty where no rule is laid.
///
/// Perturbation: skip the member where it is empty and the default's opener
/// names no `carried`.
#[test]
fn the_opener_carries_the_elections_carried() {
    assert_eq!(
        opener("s-1", &Election::default(), None),
        concat!(
            r#"{"session":"s-1","election":{"all_kinds":true,"keys":[],"carried":[]}}"#,
            "\n"
        )
    );
    let election = carrying(false, Vec::new(), "turn.started", &["loop", "request"]);
    assert_eq!(
        opener("s-1", &election, None),
        concat!(
            r#"{"session":"s-1","election":{"all_kinds":false,"keys":[],"#,
            r#""carried":[{"kind":"turn.started","paths":["loop","request"]}]}}"#,
            "\n"
        )
    );
}
