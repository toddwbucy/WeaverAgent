use super::*;
use std::io::{BufRead, BufReader};
use weaver_types::ask_ordinal::with_ordinal;

mod diagnostic_writes;

/// **The answer bound is the contract's one number**, per
/// `weaver-coordinator-state-contract` section 3: one mebibyte, which the
/// member's `ANSWER_BOUND` in `weaver-state` holds as the same number
/// under its own watch, the two crates seeing neither's constant. A
/// change to either without the other is the defect this pins.
#[test]
fn the_answer_bound_is_the_contracts_mebibyte() {
    assert_eq!(ANSWER_BOUND_BYTES, 1024 * 1024);
    // The replay answer's own, the member's `REPLAY_ANSWER_BOUND`.
    assert_eq!(REPLAY_ANSWER_BOUND_BYTES, 16 * 1024 * 1024);
    // One entry's cost is never under what the member renders for it:
    // the envelope's fixed text with the kind and a twenty-digit
    // sequence fits the allowance beside the names.
    let envelope = r#"{"envelope":{"session":"","run":"","kind":"message.system","sequence":"12345678901234567890"},"pairs":},"#;
    assert!(envelope.len() <= ENVELOPE_BYTES, "{}", envelope.len());
    // The frame's own text and its delimiter fit the allowance.
    assert!(r#"{"answer":{"identity":{"messages":[]}}}"#.len() < ANSWER_FRAME_BYTES);
    assert_eq!(
        identity_entry_cost(10, "s-1", "r-1"),
        10 + 3 + 3 + ENVELOPE_BYTES
    );
    // **The names cost what the member writes, escapes included**: a
    // quote and a backslash each render as two bytes, so a name of one
    // costs one more than its length (Codex on #92, round 6).
    // Perturbation: count `name.len()` again and this fails by two.
    assert_eq!(
        identity_entry_cost(10, "s\"1", "r\\1"),
        10 + 4 + 4 + ENVELOPE_BYTES
    );
    assert_eq!(rendered_name("s\"\\\n"), 7, "three escapes, two bytes each");
}

/// The answer's wire spelling parses to the shape, and a frame missing
/// any member of it answers nothing.
#[test]
fn the_shape_answer_parses_whole_or_not_at_all() {
    let line = concat!(
        r#"{"answer":{"shape":{"runs":[{"run":"r-1","kinds":{"load":1,"#,
        r#""turn.closed":3}},{"run":"r-2","kinds":{"load":1}}]}}}"#
    );
    let shape = parse_shape_answer(line).expect("parses");
    assert_eq!(shape.runs.len(), 2);
    assert_eq!(shape.runs[0].run, "r-1");
    assert!(
        shape.runs[0]
            .kinds
            .contains(&("turn.closed".to_string(), 3))
    );
    for malformed in [
        r#"{"answer":{"shape":{}}}"#,
        r#"{"answer":{}}"#,
        r#"{"answer":{"shape":{"runs":[{"kinds":{}}]}}}"#,
        "not json",
    ] {
        assert!(parse_shape_answer(malformed).is_none(), "{malformed}");
    }
}

/// **The read answer parses whole or not at all** (`weaver-coordinator-state-contract`
/// section 2, the eighth ask): a found value is kept as the raw JSON that
/// crossed, its members unsorted and its numbers as spelled, and the
/// not-found frame is the absence, and a found answer names the write the
/// member chose as `written` (#751's state half). A found answer without its
/// value or without `written`, a value or `written` beside `found: false` (a
/// `null` one included), a value of `null` (a written value holds no top-level
/// `null`), a `found` that is not a boolean, any further member at any level,
/// `written`'s own included, or another ask's answer is malformed and answers
/// nothing.
///
/// Perturbations: accept a further member (drop `deny_unknown_fields` from
/// the body or from `written`), answer the absence for a found answer without
/// its value, or accept a found answer without `written`; each fails here.
#[test]
fn the_read_answer_parses_whole_or_not_at_all() {
    let found = parse_read_answer(concat!(
        r#"{"answer":{"read":{"found":true,"value":{"b":1.50,"a":[-0,{"d":3,"c":4}]},"#,
        r#""written":{"run":"r-seed","sequence":2,"landed":9}}}}"#
    ));
    match found {
        Some(ReadAnswer::Found { value, written }) => {
            assert_eq!(value.get(), r#"{"b":1.50,"a":[-0,{"d":3,"c":4}]}"#);
            assert_eq!(
                written,
                weaver_trace::Written {
                    run: "r-seed".into(),
                    sequence: 2,
                    landed: Some(9)
                }
            );
        }
        other => panic!("found: {other:?}"),
    }
    assert!(matches!(
        parse_read_answer(r#"{"answer":{"read":{"found":false}}}"#),
        Some(ReadAnswer::Absent)
    ));
    for malformed in [
        r#"{"answer":{"read":{"found":true}}}"#,
        r#"{"answer":{"read":{"found":true,"value":1}}}"#,
        r#"{"answer":{"read":{"found":true,"value":1,"written":{"run":"r","sequence":1}}}}"#,
        r#"{"answer":{"read":{"found":true,"value":1,"written":{"run":"r","sequence":1,"landed":1,"x":1}}}}"#,
        r#"{"answer":{"read":{"found":true,"value":1,"written":null}}}"#,
        r#"{"answer":{"read":{"found":false,"written":{"run":"r","sequence":1,"landed":1}}}}"#,
        r#"{"answer":{"read":{"found":false,"value":1}}}"#,
        r#"{"answer":{"read":{"found":false,"value":null}}}"#,
        r#"{"answer":{"read":{"found":true,"value":null,"written":{"run":"r","sequence":1,"landed":1}}}}"#,
        r#"{"answer":{"read":{"found":"true","value":1,"written":{"run":"r","sequence":1,"landed":1}}}}"#,
        r#"{"answer":{"read":{"found":true,"value":1,"written":{"run":"r","sequence":1,"landed":1},"key":"k"}}}"#,
        r#"{"answer":{"read":{"found":false},"shape":{}}}"#,
        r#"{"answer":{"read":{"found":false}},"more":1}"#,
        r#"{"answer":{"read":{}}}"#,
        r#"{"answer":{"shape":{"runs":[]}}}"#,
        "not json",
    ] {
        assert!(parse_read_answer(malformed).is_none(), "{malformed}");
    }
}

/// **A found read's run is held to a run id's bound** (#764,
/// `weaver-coordinator-state-contract` section 2, the bound `weaver-state-Spec`
/// section 3 sets on a stamp's run): a run of 128 printable ASCII bytes, the
/// two characters JSON escapes among them, is found, and a run of 129 bytes,
/// or one holding a byte outside printable ASCII, is malformed and answers
/// nothing, which the read port converts into the absence.
///
/// Perturbations: drop the bound from the found arm, or count it at 129, or
/// admit a control or non-ASCII byte; each fails here.
#[test]
fn a_found_reads_run_is_held_to_a_run_ids_bound() {
    let answer = |run: &str| {
        format!(
            r#"{{"answer":{{"read":{{"found":true,"value":1,"written":{{"run":{},"sequence":1,"landed":1}}}}}}}}"#,
            serde_json::to_string(run).expect("a string renders")
        )
    };
    let widest = format!("{}{}", "\"\\".repeat(2), "~ ".repeat(62));
    assert_eq!(widest.len(), 128);
    for sound in ["", " ", widest.as_str()] {
        match parse_read_answer(&answer(sound)) {
            Some(ReadAnswer::Found { written, .. }) => assert_eq!(written.run, sound),
            other => panic!("{sound:?}: {other:?}"),
        }
    }
    let longer = "r".repeat(129);
    for unsound in [longer.as_str(), "r\u{1f}", "r\u{7f}", "r\t", "r\u{e9}"] {
        assert!(parse_read_answer(&answer(unsound)).is_none(), "{unsound:?}");
    }
}

/// The bounded wait converts a silent peer into a missing answer: a
/// member that never speaks costs the answer inside the bound, never a
/// hang. The bound is the constant's, so the test waits it out once.
#[test]
fn a_silent_peer_costs_the_answer_inside_the_bound() {
    let (ours, _theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let started = std::time::Instant::now();
    assert!(seam.ask_shape().is_none());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

/// **An answer that is only late retires nothing** (#1120;
/// `weaver-coordinator-state-contract` section 2's table). The first ask gets
/// none inside its bound, and the record is told its name and how long it was
/// waited for. The next ask is sent. The late answer lands while it waits and is
/// dropped by its number, though it is of the kind asked for, and the ask's own
/// answer is read.
///
/// Perturbations: retire the seam at a miss, and the second ask is never sent;
/// take an answer whatever its number, and the second ask reads the first's;
/// keep no miss, and the record is silent.
#[test]
fn an_answer_that_is_only_late_retires_nothing_and_is_dropped_by_its_number() {
    let (ours, mut peer) = UnixStream::pair().expect("pair");
    let mut seam = StateSeam::new(ours);
    assert!(seam.ask_shape().is_none(), "nobody answers");
    assert!(!seam.dead(), "the member lives");
    assert_eq!(
        seam.take_unanswered(),
        Some(Unanswered {
            ask: "shape".into(),
            waited_ms: ANSWER_BOUND_MS
        })
    );
    let member = std::thread::spawn(move || {
        let mut asked = BufReader::new(peer.try_clone().expect("the peer")).lines();
        assert_eq!(
            asked.next().unwrap().unwrap(),
            r#"{"ask":{"shape":{}},"ordinal":1}"#
        );
        assert_eq!(
            asked.next().unwrap().unwrap(),
            r#"{"ask":{"shape":{}},"ordinal":2}"#
        );
        for (run, ordinal) in [("r-late", 1), ("r-own", 2)] {
            let runs =
                format!(r#"{{"answer":{{"shape":{{"runs":[{{"run":"{run}","kinds":{{}}}}]}}}}}}"#);
            peer.write_all(with_ordinal(&runs, ordinal).as_bytes())
                .expect("answers");
        }
    });
    let shape = seam.ask_shape().expect("the next ask is answered");
    assert_eq!(shape.runs[0].run, "r-own");
    assert_eq!(seam.take_unanswered(), None);
    member.join().expect("the member");
}

/// **A late replay's answer retires nothing, whatever its size** (#1120): it may
/// be 16 mebibytes, and the next ask, whose own answer is held to one, reads past
/// it and drops it by its number. A drain that took a part of it changes nothing.
/// An answer of the next ask's own that is past its bound still ends the seam.
///
/// Perturbations: read the next ask's line to its own bound alone, and the seam
/// is dead; let any line by while a replay is owed, and the last case is answered.
#[test]
fn a_late_replay_past_the_next_asks_bound_is_dropped_by_its_number() {
    let long = |kind: &str, ordinal: u64| {
        let fill = "x".repeat(2 * ANSWER_BOUND_BYTES);
        let answer = match kind {
            "replay" => format!(
                concat!(
                    r#"{{"answer":{{"replay":{{"events":[{{"envelope":{{"session":"s","#,
                    r#""run":"r-1","kind":"message.user","sequence":"4"}},"#,
                    r#""pairs":{{"content":"{}"}}}}]}}}}}}"#
                ),
                fill
            ),
            _ => shape_of(&fill),
        };
        with_ordinal(&answer, ordinal)
    };
    for (before_the_next_ask, own_is_long) in [(0, false), (600_000, false), (0, true)] {
        let (ours, mut peer) = UnixStream::pair().expect("pair");
        let mut seam = StateSeam::new(ours);
        let late = long("replay", 1);
        let (part, rest) = late.split_at(before_the_next_ask);
        let (part, rest) = (part.to_string(), rest.to_string());
        let own = match own_is_long {
            true => long("shape", 2),
            false => with_ordinal(&shape_of("r-own"), 2),
        };
        let (tell, told) = std::sync::mpsc::channel::<()>();
        let member = std::thread::spawn(move || {
            let mut asked = BufReader::new(peer.try_clone().expect("the peer")).lines();
            assert!(asked.next().unwrap().unwrap().contains("replay"));
            told.recv().expect("the replay was given up");
            // What does not fit the channel waits for the next ask's reads.
            let mut writer = peer.try_clone().expect("the peer");
            let first = std::thread::spawn(move || writer.write_all(part.as_bytes()));
            assert!(asked.next().unwrap().unwrap().ends_with(r#""ordinal":2}"#));
            first.join().expect("the part").expect("writes");
            // A seam that is dead reads no more of either.
            let _ = peer.write_all(rest.as_bytes());
            let _ = peer.write_all(own.as_bytes());
        });
        assert_eq!(seam.ask_replay(50), None, "nobody answers");
        assert!(!seam.dead(), "the member lives");
        tell.send(()).expect("the member");
        std::thread::sleep(std::time::Duration::from_millis(50));
        let shape = seam.ask_shape();
        assert_eq!(seam.dead(), own_is_long, "{before_the_next_ask}");
        assert_eq!(
            shape.map(|shape| shape.runs[0].run.clone()),
            (!own_is_long).then(|| "r-own".to_string())
        );
        drop(seam);
        member.join().expect("the member");
    }
}

/// A `shape` answer of one run.
fn shape_of(run: &str) -> String {
    format!(r#"{{"answer":{{"shape":{{"runs":[{{"run":"{run}","kinds":{{}}}}]}}}}}}"#)
}

/// **A closed channel is the dead peer, and no miss of one ask**: nothing more
/// is asked, and `state_lost` says it once a run.
#[test]
fn a_closed_channel_retires_the_seam_and_counts_as_no_late_answer() {
    let (ours, peer) = UnixStream::pair().expect("pair");
    let mut seam = StateSeam::new(ours);
    let closer = std::thread::spawn(move || {
        let mut ask = [0u8; 64];
        let _ = (&peer).read(&mut ask);
    });
    assert!(seam.ask_shape().is_none());
    closer.join().expect("the peer");
    assert!(seam.dead());
    assert_eq!(seam.take_unanswered(), None);
}

/// The serve direction retires where a line is no answer of the seam's: a
/// malformed answer costs its ask, and a well-formed answer already waiting
/// behind it is never read, because attributing it to a later ask
/// would misplace its position in the stream.
#[test]
fn the_seam_retires_on_its_first_failure() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let mut peer = theirs;
    peer.write_all(b"garbage\n{\"answer\":{\"shape\":{\"runs\":[]}},\"ordinal\":2}\n")
        .expect("answers in advance");
    assert!(seam.ask_shape().is_none(), "a malformed answer misses");
    assert!(
        seam.ask_shape().is_none(),
        "the retired seam never reads the late well-formed answer"
    );
}

/// **The grants ask reads the surface as strings and nothing else**, per
/// the contract's fourth ask of 2026-09-04. Perturbation: accept a
/// non-string entry and the second case answers a surface with a hole
/// in it, which two readings would then compare as equal across.
#[test]
fn the_grants_ask_reads_the_surface_whole_or_not_at_all() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let mut peer = theirs;
    peer.write_all(
        b"{\"answer\":{\"grants\":{\"surface\":[\"owner 0:0\",\"mode 0640\"]}},\"ordinal\":1}\n",
    )
    .expect("answers in advance");
    let surface = seam.ask_grants().expect("answered");
    assert_eq!(
        surface,
        vec!["owner 0:0".to_string(), "mode 0640".to_string()]
    );
    let mut asked = [0u8; 64];
    let n = peer.read(&mut asked).expect("reads the ask");
    assert_eq!(
        &asked[..n],
        b"{\"ask\":{\"grants\":{}},\"ordinal\":1}\n",
        "the ask carries no members"
    );

    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let mut peer = theirs;
    peer.write_all(b"{\"answer\":{\"grants\":{\"surface\":[\"owner 0:0\",7]}},\"ordinal\":1}\n")
        .expect("answers in advance");
    assert!(
        seam.ask_grants().is_none(),
        "a non-string entry is a malformed answer"
    );
}

/// Puts `answer` on the seam in advance, runs `ask`, and answers what it
/// parsed beside what the seam was sent.
fn exchange(
    answer: &str,
    ask: &dyn Fn(&mut StateSeam) -> Option<String>,
) -> (Option<String>, String) {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let mut peer = theirs;
    peer.write_all(format!("{answer}\n").as_bytes())
        .expect("answers in advance");
    let parsed = ask(&mut seam);
    let mut asked = [0u8; 256];
    let n = peer.read(&mut asked).expect("reads the ask");
    (parsed, String::from_utf8_lossy(&asked[..n]).into_owned())
}

/// **The two save-point asks cross and their answers parse whole or
/// not at all**, per `weaver-coordinator-state-contract` section 2:
/// `restored` answers a stamp, nothing, or a refusal, and a body that is
/// none of the three is malformed; `snapshot` answers the six stamp
/// members. Each ask is spelled as the contract spells it. The live
/// `restore` ask is retired (the operator's ruling of 2026-10-08 on #99).
///
/// Perturbation: drop `turn` from `parse_stamped` and the snapshot
/// assertion on the turn fails; accept a restored body with an unknown
/// member as `Empty` and the malformed case parses.
#[test]
fn the_save_point_asks_cross_and_parse() {
    let (parsed, asked) = exchange(
        r#"{"answer":{"restored":{"lineage":{"digest":"ab","run":"r-1","sequence":41,"turn":2,"files":null}}},"ordinal":1}"#,
        &|seam| seam.ask_restored().map(|a| format!("{a:?}")),
    );
    assert_eq!(asked, "{\"ask\":{\"restored\":{}},\"ordinal\":1}\n");
    assert_eq!(
        parsed.as_deref(),
        Some(
            format!(
                "{:?}",
                RestoredAnswer::Lineage(SavePointStamp {
                    digest: "ab".into(),
                    run: "r-1".into(),
                    sequence: 41,
                    turn: 2,
                    files: None
                })
            )
            .as_str()
        )
    );
    for (answer, expected) in [
        (r#"{"answer":{"restored":{}}}"#, Some(RestoredAnswer::Empty)),
        (
            r#"{"answer":{"restored":{"refused":"schema-mismatch"}}}"#,
            Some(RestoredAnswer::Refused("schema-mismatch".into())),
        ),
        (r#"{"answer":{"restored":{"other":1}}}"#, None),
        (
            r#"{"answer":{"restored":{"lineage":{"digest":"ab"}}}}"#,
            None,
        ),
        (r#"{"answer":{"shape":{"runs":[]}}}"#, None),
    ] {
        assert_eq!(
            parse_restored_answer(answer),
            expected.map(|answered| (answered, None, None)),
            "{answer}"
        );
    }
    // **`queries` stands beside what was restored**, and never makes an
    // answer of a body that is none. Perturbation: read the body before
    // `queries` is taken out, and the empty answer is missed.
    let named = |frame_sha256: Option<&str>| {
        RowQueries::Proved(vec![weaver_trace::QueryIdentity {
            name: "a".into(),
            sha256: "0f".into(),
            frame_sha256: frame_sha256.map(str::to_string),
        }])
    };
    for (answer, expected) in [
        (
            r#"{"answer":{"restored":{"queries":[{"name":"a","sha256":"0f"}]}}}"#,
            Some((RestoredAnswer::Empty, Some(named(None)))),
        ),
        (
            r#"{"answer":{"restored":{"queries":[{"name":"a","sha256":"0f","frame_sha256":"1e"}]}}}"#,
            Some((RestoredAnswer::Empty, Some(named(Some("1e"))))),
        ),
        (
            r#"{"answer":{"restored":{"queries":[{"name":"a","sha256":"0f","frame_sha256":1}]}}}"#,
            None,
        ),
        (
            r#"{"answer":{"restored":{"queries":{"refused":"a"}}}}"#,
            Some((RestoredAnswer::Empty, Some(RowQueries::Refused("a".into())))),
        ),
        (
            r#"{"answer":{"restored":{"queries":[{"name":"a"}]}}}"#,
            None,
        ),
        (r#"{"answer":{"restored":{"queries":1}}}"#, None),
        (r#"{"answer":{"restored":{"queries":[],"other":1}}}"#, None),
    ] {
        assert_eq!(
            parse_restored_answer(answer),
            expected.map(|(answered, queries)| (answered, queries, None)),
            "{answer}"
        );
    }
    // **What landed from the changes file stands beside either of the first
    // two**, with exactly its three members (`weaver-state-Spec` section
    // 3.1). Perturbation: drop the count of the members, and the fourth is
    // read as an answer.
    let landed = weaver_trace::LandedChanges {
        run: "r-7".into(),
        count: 12,
        sequence: 90,
    };
    for (answer, expected) in [
        (
            r#"{"answer":{"restored":{"changes":{"run":"r-7","count":12,"sequence":90}}}}"#,
            Some((RestoredAnswer::Empty, None, Some(landed))),
        ),
        (r#"{"answer":{"restored":{"changes":{"run":"r-7"}}}}"#, None),
        (r#"{"answer":{"restored":{"changes":null}}}"#, None),
        (
            r#"{"answer":{"restored":{"changes":{"run":"r-7","count":12,"sequence":90,"turn":3}}}}"#,
            None,
        ),
    ] {
        assert_eq!(parse_restored_answer(answer), expected, "{answer}");
    }
    // The four legs: both answers stand in advance, and what was asked
    // is the snapshot ask followed by the acknowledgement of the digest.
    let (parsed, asked) = exchange(
        concat!(
            r#"{"answer":{"snapshot":{"ask":1,"save-point":"ab.save-point","run":"r-1","sequence":41,"turn":2,"digest":"ab","files":null}}}"#,
            "\n",
            r#"{"answer":{"finished":{"ask":1,"save-point":"ab.save-point"}}}"#
        ),
        &|seam| seam.ask_snapshot(None).ok().map(|a| format!("{a:?}")),
    );
    assert_eq!(
        asked,
        concat!(
            "{\"ask\":{\"snapshot\":{\"ask\":1,\"files\":null}}}\n",
            "{\"acknowledge\":{\"snapshot\":{\"ask\":1,\"digest\":\"ab\"}}}\n"
        )
    );
    // A finished answer naming another file, or none, is the finished
    // leg missed. Perturbation: skip the name's comparison and the first
    // case parses.
    let (parsed_other, _) = exchange(
        concat!(
            r#"{"answer":{"snapshot":{"ask":1,"save-point":"ab.save-point","run":"r-1","sequence":41,"turn":2,"digest":"ab","files":null}}}"#,
            "\n",
            r#"{"answer":{"finished":{"ask":1,"save-point":"other.save-point"}}}"#
        ),
        &|seam| seam.ask_snapshot(None).err().map(|leg| format!("{leg:?}")),
    );
    assert_eq!(parsed_other.as_deref(), Some("Finished"));
    let (parsed_none, _) = exchange(
        r#"{"answer":{"snapshot":{"ask":1,"save-point":"ab.save-point","run":"r-1","sequence":41,"turn":2,"digest":"ab","files":null}}}"#,
        &|seam| seam.ask_snapshot(None).err().map(|leg| format!("{leg:?}")),
    );
    assert_eq!(parsed_none.as_deref(), Some("Finished"));
    let taken = SavePointTaken {
        name: "ab.save-point".into(),
        stamp: SavePointStamp {
            digest: "ab".into(),
            run: "r-1".into(),
            sequence: 41,
            turn: 2,
            files: None,
        },
    };
    assert_eq!(parsed, Some(format!("{taken:?}")));
    assert!(
        parse_snapshot_answer(
            r#"{"answer":{"snapshot":{"ask":1,"save-point":"x","run":"r","sequence":1,"digest":"d"}}}"#
        )
        .is_none(),
        "a stamp without its turn is malformed"
    );
    assert!(
        parse_snapshot_answer(
            r#"{"answer":{"snapshot":{"save-point":"x","run":"r","sequence":1,"turn":1,"digest":"d","files":null}}}"#
        )
        .is_none(),
        "an answer without its ordinal is malformed (Codex on #94, round 10)"
    );
}

/// **The identity material's one source**, per `weaver-coordinator-Spec`
/// section 6.1 on the ruling of 2026-10-06: an empty answer is an agent
/// not yet seeded and opens with no prefix, a prefix rebuilds from its
/// pairs, and a half-read one refuses. Perturbation: skip the rebuild's
/// `content` and the rebuilt prefix carries no text.
#[test]
fn the_identity_material_has_one_source_and_one_rule() {
    assert_eq!(
        identity_material(&[]),
        Some(Vec::new()),
        "an empty answer is an unseeded agent, which opens with no prefix"
    );
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let mut peer = theirs;
    peer.write_all(
        concat!(
            r#"{"answer":{"identity":{"messages":[{"envelope":{"session":"s","run":"r-1","#,
            r#""kind":"message.system","sequence":"3"},"pairs":{"role":"system","#,
            r#""content":[{"type":"text","text":"You are Karl."}]}}]}},"ordinal":1}"#,
            "\n"
        )
        .as_bytes(),
    )
    .expect("answers in advance");
    let held = seam.ask_identity_within(ANSWER_BOUND_MS).expect("answered");
    let material = identity_material(&held).expect("rebuilds");
    assert_eq!(material.len(), 1);
    assert!(matches!(material[0].role, weaver_traits::Role::System));
    assert!(
        matches!(&material[0].content[0], weaver_traits::ContentBlock::Text { text } if text == "You are Karl.")
    );
    let mut asked = [0u8; 64];
    let n = peer.read(&mut asked).expect("reads the ask");
    assert_eq!(&asked[..n], b"{\"ask\":{\"identity\":{}},\"ordinal\":1}\n");
    let half = vec![Recalled {
        kind: "message.system".into(),
        run: "r-1".into(),
        turn: None,
        sequence: "3".into(),
        pairs: vec![("role".into(), "\"system\"".into())],
    }];
    assert!(
        identity_material(&half).is_none(),
        "a prefix without content refuses"
    );
}

/// **A seated message's digest is over its text blocks joined in order**,
/// per `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
/// 2026-11-18 (#617): the text the family renders for the message, so a
/// prompt split across two blocks is named as the one text it renders as,
/// and a one-block prompt by the sha256 of its text. Nothing seated is no
/// entry. Perturbation: digest the first block alone, or each block
/// separately, and the split prompt's entry fails.
#[test]
fn a_seated_message_is_named_by_the_digest_of_its_text() {
    use sha2::{Digest, Sha256};
    let sha = |text: &str| format!("{:x}", Sha256::digest(text.as_bytes()));
    let text = |text: &str| weaver_traits::ContentBlock::Text { text: text.into() };
    let system = |content| weaver_traits::Message {
        role: weaver_traits::Role::System,
        content,
    };
    assert_eq!(seated_digests(&[]), Vec::<String>::new());
    assert_eq!(
        seated_digests(&[
            system(vec![text("You are Karl.")]),
            system(vec![text("Answer "), text("briefly.")]),
        ]),
        vec![sha("You are Karl."), sha("Answer briefly.")],
        "one entry per message, in seating order, each over its text joined"
    );
}

/// An answer still unframed past the byte bound retires the seam
/// inside the bound rather than growing the turn path's memory.
#[test]
fn an_unframed_flood_retires_the_seam_inside_the_bound() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let responder = std::thread::spawn(move || {
        let mut peer = theirs;
        let mut taken = [0u8; 256];
        let _ = peer.read(&mut taken).expect("reads the ask");
        let flood = vec![b'x'; 2 * ANSWER_BOUND_BYTES];
        let _ = peer.write_all(&flood);
    });
    let started = std::time::Instant::now();
    assert!(seam.ask_shape().is_none());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    drop(seam);
    responder.join().expect("responder");
}

/// A peer that answers is read whole across the seam.
#[test]
fn an_answering_peer_is_read() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let responder = std::thread::spawn(move || {
        let mut peer = theirs;
        let mut taken = [0u8; 256];
        let count = peer.read(&mut taken).expect("reads the ask");
        assert_eq!(&taken[..count], b"{\"ask\":{\"shape\":{}},\"ordinal\":1}\n");
        peer.write_all(
            b"{\"answer\":{\"shape\":{\"runs\":[{\"run\":\"r-1\",\"kinds\":{\"load\":1}}]}},\"ordinal\":1}\n",
        )
        .expect("answers");
    });
    let shape = seam.ask_shape().expect("answered");
    assert_eq!(shape.runs[0].run, "r-1");
    responder.join().expect("responder");
}

/// **A bound past the poll's ceiling is waited out, not answered at
/// the ceiling**, per the replay port's clause: `poll` takes a `u16` of
/// milliseconds, and a wait that ended when one poll expired would
/// answer `None` early to a caller who asked for longer - on precisely
/// the ask whose clause exists so the loop may wait as long as a
/// preload is worth. Both halves are watched here, the arithmetic and
/// the re-arm, the ceiling being lowered under `cfg(test)` so the
/// behavioural half costs milliseconds rather than the minute the
/// production ceiling would.
///
/// Perturbation: read a clamped poll's expiry as the deadline and the
/// silent-peer half fails, returning near the ceiling instead of near
/// the bound. The defect this watch exists for was measured live at
/// the review seat before the re-arm landed, an `ask_replay(120_000)`
/// answering `None` at 65.551 seconds.
#[test]
fn a_bound_past_the_ceiling_is_waited_out() {
    use std::time::Duration;
    // The arithmetic: one poll is a slice of what remains.
    assert_eq!(
        StateSeam::poll_slice(Duration::from_millis(120_000)),
        POLL_CEILING_MS
    );
    assert_eq!(StateSeam::poll_slice(Duration::from_millis(10)), 10);
    assert_eq!(StateSeam::poll_slice(Duration::from_millis(0)), 0);

    // The re-arm: a silent peer and a bound many ceilings long is
    // waited out to the bound, the deadline ending the wait and not
    // the poll.
    let bound_ms = u64::from(POLL_CEILING_MS) * 8;
    let (ours, _theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let started = std::time::Instant::now();
    assert!(seam.ask_replay(bound_ms).is_none(), "the silence costs it");
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_millis(bound_ms),
        "the wait reaches the caller's bound, not the ceiling: {waited:?}"
    );
}

/// **The recall answer parses under its own name**, the sibling of the
/// replay parse and the other caller of the shared event read: the
/// envelope's facts including the run, the pairs as custody kept them,
/// and a frame under the replay's name is not a recall answer. Nothing
/// watched this path before the audit of 2026-08-26 found the shared
/// refactor unwatched on the recall side.
#[test]
fn the_recall_answer_parses_under_its_own_name() {
    let events = parse_recall_answer(concat!(
        r#"{"answer":{"recall":{"events":[{"envelope":{"session":"s","run":"r-2","#,
        r#""turn":"t-9","kind":"message.user","sequence":"11"},"#,
        r#""pairs":{"content":[{"type":"text","text":"the plan"}]}}]}}}"#
    ))
    .expect("parses")
    .events;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].run, "r-2");
    assert_eq!(events[0].turn.as_deref(), Some("t-9"));
    assert_eq!(events[0].kind, "message.user");
    assert_eq!(events[0].pairs.len(), 1);
    assert_eq!(events[0].pairs[0].0, "content");
    assert!(
        events[0].pairs[0].1.contains("the plan"),
        "the pairs cross as custody kept them"
    );
    assert!(
        parse_recall_answer(r#"{"answer":{"replay":{"events":[]}}}"#).is_none(),
        "the two answers stay apart by name"
    );
    assert!(
        parse_recall_answer(concat!(
            r#"{"answer":{"recall":{"events":[{"envelope":{"session":"s",""#,
            r#"turn":"t-9","kind":"message.user","sequence":"11"},"pairs":{}}]}}}"#
        ))
        .is_none(),
        "an envelope missing the run fails the parse whole"
    );
}

/// **The replay ask crosses under its own name and reads the answer's
/// shape back**, per `weaver-coordinator-Spec` section 6's 2026-08-24
/// clause: the wire ask is the contract's, the caller's bound is the
/// wait, and the answer parses as the distillate's shape served back,
/// envelope and pairs, whole or not at all. A frame under the recall's
/// name is not a replay answer, which is what pins the two parses
/// apart.
#[test]
fn the_replay_ask_crosses_and_its_answer_parses() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let responder = std::thread::spawn(move || {
        let mut peer = theirs;
        let mut taken = [0u8; 256];
        let count = peer.read(&mut taken).expect("reads the ask");
        assert_eq!(
            &taken[..count],
            b"{\"ask\":{\"replay\":{}},\"ordinal\":1}\n"
        );
        peer.write_all(
            b"{\"answer\":{\"replay\":{\"events\":[{\"envelope\":{\"session\":\"s\",\
            \"run\":\"r-1\",\"kind\":\"model.output\",\"sequence\":\"4\"},\
            \"pairs\":{}}]}},\"ordinal\":1}\n",
        )
        .expect("answers");
    });
    let Some(ReplayAnswer::Events(events)) = seam.ask_replay(2_000) else {
        panic!("answered its events");
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "model.output");
    assert_eq!(events[0].run, "r-1");
    assert_eq!(events[0].sequence, "4");
    responder.join().expect("responder");

    // The recall's name does not parse as a replay answer.
    assert!(
        parse_replay_answer("{\"answer\":{\"recall\":{\"events\":[]}}}").is_none(),
        "the two answers stay apart by name"
    );
}

/// **A replay answer has its own bound, and one past it answers its size**,
/// per `weaver-coordinator-state-contract` section 3. Events of just under sixteen
/// mebibytes are read whole, a frame that names its size and the bound is read
/// at once and leaves the seam standing, and an `identity` answer keeps the one
/// mebibyte.
///
/// Perturbation: read the replay under `ANSWER_BOUND_BYTES` and the first
/// misses; read the identity under the replay's bound and the last answers;
/// drop the `past-bound` arm of the parse and the second misses.
#[test]
fn a_replay_answer_is_read_to_its_own_bound_and_past_it_by_its_size() {
    let answering = |answer: String| {
        let (ours, theirs) = UnixStream::pair().expect("pair");
        ours.set_nonblocking(true).expect("nonblocking");
        let peer = std::thread::spawn(move || {
            let mut peer = theirs;
            let mut taken = [0u8; 256];
            let _ = peer.read(&mut taken).expect("reads the ask");
            // A reader that stops at its bound closes while this writes.
            let _ = peer.write_all(answer.as_bytes());
            let _ = peer.read(&mut taken);
        });
        (StateSeam::new(ours), peer)
    };
    let of = |name: &str, list: &str, bytes: usize| {
        let head = format!(
            concat!(
                r#"{{"answer":{{"{}":{{"{}":[{{"envelope":{{"session":"s","run":"r-1","#,
                r#""kind":"message.user","sequence":"4"}},"pairs":{{"content":""#
            ),
            name, list
        );
        let tail = "\"}}]}}}\n";
        let number = with_ordinal("{}", 1).len() - "{}\n".len();
        let fill = "x".repeat(bytes - number - head.len() - tail.len());
        with_ordinal(&(head + &fill + tail), 1)
    };

    let (mut seam, peer) = answering(of("replay", "events", REPLAY_ANSWER_BOUND_BYTES));
    let Some(ReplayAnswer::Events(events)) = seam.ask_replay(60_000) else {
        panic!("an answer at the bound is read whole");
    };
    assert_eq!(events.len(), 1);
    assert!(events[0].pairs[0].1.len() > REPLAY_ANSWER_BOUND_BYTES - 300);
    drop(seam);
    peer.join().expect("the member");

    let past = r#"{"answer":{"replay":{"past-bound":{"bytes":16777217,"bound":16777216}}}}"#;
    let (mut seam, peer) = answering(with_ordinal(past, 1));
    assert_eq!(
        seam.ask_replay(60_000),
        Some(ReplayAnswer::PastBound {
            bytes: 16_777_217,
            bound: 16_777_216
        })
    );
    assert!(!seam.dead, "an answered ask leaves the seam standing");
    drop(seam);
    peer.join().expect("the member");

    let (mut seam, peer) = answering(of("identity", "messages", 2 * ANSWER_BOUND_BYTES));
    assert!(seam.ask_identity_within(60_000).is_none());
    drop(seam);
    peer.join().expect("the member");
}

/// **An answer that does not fit is no dead member**, per
/// `weaver-coordinator-state-contract` section 3: the ask gets nothing, the size
/// is held once for the record, and the next ask is answered. A frame that says
/// more than the size is malformed, and retires the seam as it did.
///
/// Perturbation: let `missed` retire the seam whatever the member said, and the
/// second ask answers nothing; take the size from any frame that holds one, and
/// the malformed frame leaves the seam standing; take it for any ask, and the
/// other ask's does.
#[test]
fn an_answer_past_the_bound_leaves_the_member_alive() {
    // `behind` says its number in its body; every other ask's is echoed.
    let past = |ask: &str| {
        let size = format!(
            r#"{{"answer":{{"{ask}":{{"past-bound":{{"bytes":1048577,"bound":1048576}}}}}}}}"#
        );
        match ask {
            "behind" => size + "\n",
            _ => with_ordinal(&size, 1),
        }
    };
    let seam = || {
        let (ours, theirs) = UnixStream::pair().expect("pair");
        (StateSeam::new(ours), theirs)
    };
    for ask in ["shape", "identity", "query", "behind"] {
        let (mut seam, mut member) = seam();
        member.write_all(past(ask).as_bytes()).expect("the size");
        let params = serde_json::value::RawValue::from_string("{}".into()).expect("raw");
        let nothing = match ask {
            "shape" => seam.ask_shape().is_none(),
            "identity" => seam.ask_identity_within(ANSWER_BOUND_MS).is_none(),
            "query" => seam.ask_query("q", &params).is_none(),
            _ => seam.ask_behind().is_none(),
        };
        assert!(nothing && !seam.dead(), "{ask}");
        let next = if ask == "behind" { 1 } else { 2 };
        member
            .write_all(with_ordinal(r#"{"answer":{"shape":{"runs":[]}}}"#, next).as_bytes())
            .expect("the next answer");
        assert!(
            seam.ask_shape().is_some(),
            "{ask}: the next ask is answered"
        );
        assert_eq!(seam.take_past_bound(), None, "{ask}: a later ask clears it");
    }
    let (mut asked, mut member) = seam();
    member
        .write_all(past("shape").as_bytes())
        .expect("the size");
    assert!(asked.ask_shape().is_none());
    let size = PastBound {
        ask: "shape".into(),
        bytes: 1_048_577,
        bound: 1_048_576,
    };
    assert_eq!(asked.take_past_bound(), Some(size));
    assert_eq!(asked.take_past_bound(), None, "once");

    let (mut other, mut member) = seam();
    member
        .write_all(past("identity").as_bytes())
        .expect("another ask's size");
    assert!(
        other.ask_shape().is_none() && other.dead(),
        "the size of another ask's answer is no answer to this one"
    );

    let (mut malformed, mut member) = seam();
    let more = past("shape").replace("}}},", "},\"note\":1}},");
    member.write_all(more.as_bytes()).expect("the frame");
    assert!(malformed.ask_shape().is_none() && malformed.dead());
}

/// **A missed snapshot leg leaves the seam alive and the next ask drains
/// what arrived late**, per `weaver-coordinator-Spec` section 6 (Codex on
/// #94, round 4): the member answering past the bound costs the answer
/// leg, the late answer and the part of a line behind it are drained at
/// the retry, and the retry reads its own answer. Perturbation: keep the
/// dead flag on the missed answer and the retry answers `MemberDead`;
/// skip the drain and the retry acknowledges the late digest and misses
/// its finished leg.
#[test]
fn a_missed_snapshot_leg_is_retried_over_a_drained_seam() {
    use std::io::BufRead;
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    seam.snapshot_answer_bound_ms = ANSWER_BOUND_MS;
    let (to_peer, at_peer) = std::sync::mpsc::channel::<()>();
    let (to_us, at_us) = std::sync::mpsc::channel::<()>();
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut asked = Vec::new();
        let mut line = String::new();
        reader.read_line(&mut line).expect("the first ask");
        asked.push(line.clone());
        at_peer.recv().expect("told the bound expired");
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":1,"save-point":"late.save-point","run":"r-1","sequence":1,"turn":1,"digest":"late","files":null}}}"#,
                    "\n",
                    "{\"part"
                )
                .as_bytes(),
            )
            .expect("the late answer and a part of a line");
        to_us.send(()).expect("says so");
        line.clear();
        reader.read_line(&mut line).expect("the retry");
        asked.push(line.clone());
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":2,"save-point":"fresh.save-point","run":"r-1","sequence":1,"turn":1,"digest":"fresh","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers the retry");
        line.clear();
        reader.read_line(&mut line).expect("the acknowledgement");
        asked.push(line.clone());
        writer
            .write_all(
                b"{\"answer\":{\"finished\":{\"ask\":2,\"save-point\":\"fresh.save-point\"}}}\n",
            )
            .expect("finishes");
        asked
    });
    assert!(matches!(
        seam.ask_snapshot(None),
        Err(weaver_types::SavePointLeg::Answer)
    ));
    to_peer.send(()).unwrap();
    at_us.recv().unwrap();
    let taken = seam
        .ask_snapshot(None)
        .expect("the retry is read as its own over the drained seam");
    assert_eq!(taken.stamp.digest, "fresh");
    let asked = peer.join().unwrap();
    assert_eq!(
        asked,
        vec![
            "{\"ask\":{\"snapshot\":{\"ask\":1,\"files\":null}}}\n".to_string(),
            "{\"ask\":{\"snapshot\":{\"ask\":2,\"files\":null}}}\n".to_string(),
            "{\"acknowledge\":{\"snapshot\":{\"ask\":2,\"digest\":\"fresh\"}}}\n".to_string(),
        ]
    );
}

/// **A late answer is dropped by its number, not by timing**, per
/// `weaver-coordinator-Spec` section 6 (Codex on #94, round 10): the member
/// answers the first ask only after the retry's ask has arrived, past
/// the drain, then answers the retry; the harness reads past the answer
/// carrying ask 1 to the one carrying ask 2 and acknowledges that one,
/// so a slow member never leaves the retry one answer behind.
/// Perturbation: ignore the ordinal and the stale answer is taken as the
/// retry's, the acknowledgement names "late" and the finished leg misses.
#[test]
fn a_late_answer_is_dropped_by_its_number_and_the_retrys_is_read() {
    use std::io::BufRead;
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    seam.snapshot_answer_bound_ms = ANSWER_BOUND_MS;
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut asked = Vec::new();
        let mut line = String::new();
        reader.read_line(&mut line).expect("the first ask");
        asked.push(line.clone());
        // Silent past the bound: the first ask misses.
        line.clear();
        reader.read_line(&mut line).expect("the retry");
        asked.push(line.clone());
        // The late answer to ask 1 lands after the retry's ask, past any
        // drain, then the retry's own.
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":1,"save-point":"late.save-point","run":"r-1","sequence":1,"turn":1,"digest":"late","files":null}}}"#,
                    "\n",
                    r#"{"answer":{"snapshot":{"ask":2,"save-point":"fresh.save-point","run":"r-1","sequence":1,"turn":1,"digest":"fresh","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers late and then the retry");
        line.clear();
        reader.read_line(&mut line).expect("the acknowledgement");
        asked.push(line.clone());
        writer
            .write_all(
                b"{\"answer\":{\"finished\":{\"ask\":2,\"save-point\":\"fresh.save-point\"}}}\n",
            )
            .expect("finishes the retry's");
        asked
    });
    assert!(matches!(
        seam.ask_snapshot(None),
        Err(weaver_types::SavePointLeg::Answer)
    ));
    let taken = seam
        .ask_snapshot(None)
        .expect("the retry reads past the late answer to its own");
    assert_eq!(taken.stamp.digest, "fresh");
    let asked = peer.join().unwrap();
    assert_eq!(
        asked[2],
        "{\"acknowledge\":{\"snapshot\":{\"ask\":2,\"digest\":\"fresh\"}}}\n"
    );
}

/// **A late frame the drain cuts is discarded through its end** (#140;
/// `weaver-coordinator-Spec` section 6): the member's late answer to ask 1
/// arrives split, its first part before the retry's drain (after the
/// missed wait, or inside it) and the rest after the retry's ask, followed
/// by the retry's own answer. The harness discards the rest through its
/// newline and reads ask 2's answer. Perturbations: drop the discarding
/// state and the first case misses the retry's answer leg on the suffix;
/// drop the kept residual at the missed wait and the second case does.
#[test]
fn a_late_frame_split_across_the_drain_is_discarded_through_its_end() {
    for prefix_inside_the_wait in [false, true] {
        use std::io::BufRead;
        let (ours, theirs) = UnixStream::pair().expect("pair");
        ours.set_nonblocking(true).expect("nonblocking");
        let mut seam = StateSeam::new(ours);
        seam.snapshot_answer_bound_ms = 300;
        let late = r#"{"answer":{"snapshot":{"ask":1,"save-point":"late.save-point","run":"r-1","sequence":1,"turn":1,"digest":"late","files":null}}}"#;
        let (prefix, suffix) = late.split_at(40);
        let (missed_tx, missed_rx) = std::sync::mpsc::channel::<()>();
        let (written_tx, written_rx) = std::sync::mpsc::channel::<()>();
        let peer = std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
            let mut writer = theirs;
            let mut line = String::new();
            reader.read_line(&mut line).expect("the first ask");
            if prefix_inside_the_wait {
                writer.write_all(prefix.as_bytes()).expect("the first part");
            }
            missed_rx.recv().expect("the first ask missed");
            if !prefix_inside_the_wait {
                writer.write_all(prefix.as_bytes()).expect("the first part");
            }
            written_tx.send(()).expect("written");
            line.clear();
            reader.read_line(&mut line).expect("the retry");
            writer
                .write_all(
                    format!(
                        "{suffix}\n{}\n",
                        r#"{"answer":{"snapshot":{"ask":2,"save-point":"fresh.save-point","run":"r-1","sequence":1,"turn":1,"digest":"fresh","files":null}}}"#
                    )
                    .as_bytes(),
                )
                .expect("the rest, then the retry's answer");
            line.clear();
            reader.read_line(&mut line).expect("the acknowledgement");
            writer
                .write_all(
                    b"{\"answer\":{\"finished\":{\"ask\":2,\"save-point\":\"fresh.save-point\"}}}\n",
                )
                .expect("finishes the retry's");
        });
        assert!(matches!(
            seam.ask_snapshot(None),
            Err(weaver_types::SavePointLeg::Answer)
        ));
        missed_tx.send(()).expect("the miss is said");
        // The first part stands in the channel before the retry drains.
        written_rx.recv().expect("the first part is written");
        let taken = seam.ask_snapshot(None).unwrap_or_else(|leg| {
            panic!("the retry reads its own answer past the cut frame ({prefix_inside_the_wait}): {leg:?}")
        });
        assert_eq!(taken.stamp.digest, "fresh");
        peer.join().unwrap();
    }
}

/// **A late `finished` frame of the ask before is dropped by its number
/// while the retry's answer is awaited**, per `weaver-coordinator-Spec`
/// section 6 (Codex on #94, round 11): the member finishes ask 1 only
/// after the retry's ask arrived, past the drain, then answers ask 2;
/// the harness drops the finished frame carrying ask 1 and reads ask
/// 2's answer. Perturbation: judge the awaited kind alone again and the
/// retry misses its answer leg on the finished frame.
#[test]
fn a_late_finished_frame_is_dropped_by_its_number_while_the_retry_is_awaited() {
    use std::io::BufRead;
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut line = String::new();
        reader.read_line(&mut line).expect("the first ask");
        // Ask 1 is answered at once; its finished frame comes only after
        // the retry's ask.
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":1,"save-point":"one.save-point","run":"r-1","sequence":1,"turn":1,"digest":"one","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers ask 1");
        line.clear();
        reader
            .read_line(&mut line)
            .expect("the acknowledgement of ask 1");
        // Silent past the bound: the finished leg misses.
        line.clear();
        reader.read_line(&mut line).expect("the retry's ask");
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"finished":{"ask":1,"save-point":"one.save-point"}}}"#,
                    "\n",
                    r#"{"answer":{"snapshot":{"ask":2,"save-point":"two.save-point","run":"r-1","sequence":1,"turn":1,"digest":"two","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("finishes ask 1 late, then answers ask 2");
        line.clear();
        reader
            .read_line(&mut line)
            .expect("the acknowledgement of ask 2");
        writer
            .write_all(
                b"{\"answer\":{\"finished\":{\"ask\":2,\"save-point\":\"two.save-point\"}}}\n",
            )
            .expect("finishes ask 2");
        line
    });
    assert!(matches!(
        seam.ask_snapshot(None),
        Err(weaver_types::SavePointLeg::Finished)
    ));
    let taken = seam
        .ask_snapshot(None)
        .expect("the retry reads past the late finished frame to its own answer");
    assert_eq!(taken.stamp.digest, "two");
    assert_eq!(
        peer.join().unwrap(),
        "{\"acknowledge\":{\"snapshot\":{\"ask\":2,\"digest\":\"two\"}}}\n"
    );
}

/// **A late snapshot-protocol frame is never another ask's answer**,
/// per `weaver-coordinator-Spec` section 6: the answer leg of snapshot ask
/// 1 misses, the seam settles, and only after the recall ask has
/// arrived does the member send the late answer for ask 1 and then the
/// recall's; the recall reads past the late frame to its own answer
/// inside the same bound and the seam stays alive for the snapshot ask
/// that follows. Perturbation: take the first line as the answer again
/// and the recall misses on the late frame, retiring the seam.
#[test]
fn a_late_snapshot_frame_is_dropped_by_a_later_ask_of_another_kind() {
    use std::io::BufRead;
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    seam.snapshot_answer_bound_ms = ANSWER_BOUND_MS;
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut asked = Vec::new();
        let mut line = String::new();
        reader.read_line(&mut line).expect("the snapshot ask");
        asked.push(line.clone());
        // Silent past the bound: the answer leg misses.
        line.clear();
        reader.read_line(&mut line).expect("the recall ask");
        asked.push(line.clone());
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":1,"save-point":"late.save-point","run":"r-1","sequence":1,"turn":1,"digest":"late","files":null}}}"#,
                    "\n",
                    r#"{"answer":{"recall":{"events":[]}},"ordinal":1}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers ask 1 late, then the recall");
        line.clear();
        reader
            .read_line(&mut line)
            .expect("the second snapshot ask");
        asked.push(line.clone());
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":2,"save-point":"two.save-point","run":"r-1","sequence":1,"turn":1,"digest":"two","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers ask 2");
        line.clear();
        reader.read_line(&mut line).expect("the acknowledgement");
        writer
            .write_all(
                b"{\"answer\":{\"finished\":{\"ask\":2,\"save-point\":\"two.save-point\"}}}\n",
            )
            .expect("finishes ask 2");
        asked
    });
    assert!(matches!(
        seam.ask_snapshot(None),
        Err(weaver_types::SavePointLeg::Answer)
    ));
    let recalled = seam
        .ask_recall(None)
        .expect("the recall reads past the late snapshot frame to its own answer");
    assert!(recalled.events.is_empty() && recalled.omitted.is_none());
    let taken = seam
        .ask_snapshot(None)
        .expect("the seam is alive for the snapshot ask that follows");
    assert_eq!(taken.stamp.digest, "two");
    let asked = peer.join().unwrap();
    assert_eq!(asked[1], "{\"ask\":{\"recall\":{}},\"ordinal\":1}\n");
}

/// **The `restored` ask has its own bound** (the operator's ruling of
/// 2026-10-08 on #99, N1): a member that answers `restored` two and a
/// half seconds after the ask, past the small asks' two, as a member
/// still seating a large image does, is read as answered. Perturbation:
/// wait it on `ANSWER_BOUND_MS` again and the ask answers nothing.
#[test]
fn a_restored_answer_past_the_small_bound_is_read() {
    use std::io::BufRead;
    assert_eq!(RESTORED_ANSWER_BOUND_MS, 120_000);
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut line = String::new();
        reader.read_line(&mut line).expect("the restored ask");
        std::thread::sleep(std::time::Duration::from_millis(ANSWER_BOUND_MS + 500));
        writer
            .write_all(b"{\"answer\":{\"restored\":{}},\"ordinal\":1}\n")
            .expect("answers past the small bound");
    });
    assert_eq!(seam.ask_restored(), Some(RestoredAnswer::Empty));
    peer.join().unwrap();
}

/// **The snapshot's answer leg has its own bound**, per
/// `weaver-coordinator-Spec` section 6 on the operator's ruling of
/// 2026-10-08: a member that answers the snapshot two and a half seconds
/// after the ask, past the small asks' two, is read as taken, the image
/// being written before the answer. Perturbation: wait the answer leg
/// on `ANSWER_BOUND_MS` again and the leg misses as `Answer`.
#[test]
fn a_snapshot_answered_past_the_small_bound_is_taken() {
    use std::io::BufRead;
    assert_eq!(SNAPSHOT_ANSWER_BOUND_MS, 120_000);
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        let mut line = String::new();
        reader.read_line(&mut line).expect("the snapshot ask");
        std::thread::sleep(std::time::Duration::from_millis(ANSWER_BOUND_MS + 500));
        writer
            .write_all(
                concat!(
                    r#"{"answer":{"snapshot":{"ask":1,"save-point":"slow.save-point","run":"r-1","sequence":1,"turn":1,"digest":"slow","files":null}}}"#,
                    "\n"
                )
                .as_bytes(),
            )
            .expect("answers past the small bound");
        line.clear();
        reader.read_line(&mut line).expect("the acknowledgement");
        writer
            .write_all(
                b"{\"answer\":{\"finished\":{\"ask\":1,\"save-point\":\"slow.save-point\"}}}\n",
            )
            .expect("finishes");
    });
    let taken = seam
        .ask_snapshot(None)
        .expect("the slow answer is inside the answer leg's own bound");
    assert_eq!(taken.stamp.digest, "slow");
    peer.join().unwrap();
}

/// **The finished leg has what is left of the snapshot's bound**
/// (`weaver-coordinator-Spec` section 6): a member whose room syncs slowly
/// answers `finished` two and a half seconds after the acknowledgement, past
/// the small asks' two, and the save point is taken. Perturbation: wait the
/// leg on `ANSWER_BOUND_MS` alone and it misses as `Finished`. **The two legs
/// share one bound**: with none of it left, the leg waits the small asks' two
/// seconds and no more. Perturbation: give the leg a bound of its own, and
/// the second half waits past them.
#[test]
fn a_finished_answer_has_the_rest_of_the_snapshots_bound() {
    use std::io::BufRead;
    let ask = |bound_ms: Option<u64>, after_ms: u64, finished_after_ms: Option<u64>| {
        let (ours, theirs) = UnixStream::pair().expect("pair");
        ours.set_nonblocking(true).expect("nonblocking");
        let mut seam = StateSeam::new(ours);
        if let Some(bound_ms) = bound_ms {
            seam.snapshot_answer_bound_ms = bound_ms;
        }
        let peer = std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
            let mut writer = theirs;
            let mut line = String::new();
            reader.read_line(&mut line).expect("the snapshot ask");
            std::thread::sleep(std::time::Duration::from_millis(after_ms));
            writer
                .write_all(
                    concat!(
                        r#"{"answer":{"snapshot":{"ask":1,"save-point":"slow.save-point","run":"r-1","sequence":1,"turn":1,"digest":"slow","files":null}}}"#,
                        "\n"
                    )
                    .as_bytes(),
                )
                .expect("answers");
            line.clear();
            reader.read_line(&mut line).expect("the acknowledgement");
            let Some(after_ms) = finished_after_ms else {
                // Silent until the asker gives up and closes its end.
                line.clear();
                let _ = reader.read_line(&mut line);
                return;
            };
            std::thread::sleep(std::time::Duration::from_millis(after_ms));
            writer
                .write_all(
                    b"{\"answer\":{\"finished\":{\"ask\":1,\"save-point\":\"slow.save-point\"}}}\n",
                )
                .expect("finishes");
        });
        let began = std::time::Instant::now();
        let taken = seam.ask_snapshot(None).map(|taken| taken.stamp.digest);
        let waited = began.elapsed();
        drop(seam);
        peer.join().unwrap();
        (taken, waited)
    };
    std::thread::scope(|both| {
        let slow = both.spawn(|| ask(None, 0, Some(ANSWER_BOUND_MS + 500)));
        let none_left = both.spawn(|| ask(Some(2_500), 2_400, None));
        let (taken, _) = slow.join().unwrap();
        assert_eq!(taken.expect("inside the snapshot's bound"), "slow");
        let (missed, waited) = none_left.join().unwrap();
        assert!(matches!(missed, Err(weaver_types::SavePointLeg::Finished)));
        let least = std::time::Duration::from_millis(2_400 + ANSWER_BOUND_MS);
        assert!(waited >= least, "{waited:?}");
        assert!(
            waited < least + std::time::Duration::from_millis(400),
            "{waited:?}"
        );
    });
}

/// **The query answer is one of its three forms and nothing else** (the
/// contract's ninth ask): the value kept as the raw JSON that crossed, its
/// members in the member's order, the mark read beside it; a refusal by one
/// of the six reasons and no mark; everything else malformed, a value past
/// `QUERY_ANSWER_BOUND` among it.
///
/// Perturbations: parse the value through `serde_json::Value`, and its
/// members sort; admit a refusal of another reason, or one carrying a mark;
/// read a `null` origin as none; drop `filter` from the marks; drop the row
/// width check or the bound; each fails here.
#[test]
fn the_query_answer_is_one_of_its_three_forms() {
    let answered = parse_query_answer(
        r#"{"answer":{"query":{"columns":["v","n"],"rows":[[{"b":1,"a":2},-9223372036854775808]],"more":true},"origin":"tool"}}"#,
    );
    let Some(QueryAnswer::Answered { value, origin }) = answered else {
        panic!("not answered: {answered:?}");
    };
    assert_eq!(
        value.get(),
        r#"{"columns":["v","n"],"rows":[[{"b":1,"a":2},-9223372036854775808]],"more":true}"#
    );
    assert_eq!(origin, Some(AnswerOrigin::Held(weaver_trace::Origin::Tool)));
    assert!(matches!(
        parse_query_answer(r#"{"answer":{"query":{"columns":[],"rows":[],"more":false}}}"#),
        Some(QueryAnswer::Answered { origin: None, .. })
    ));
    // Every mark the member spells reads as its own, `filter` as no member
    // of the record's six (`state-management-spec-16` TF-ROW).
    use weaver_trace::Origin;
    for (spelled, mark, recorded) in [
        (
            "external",
            AnswerOrigin::Held(Origin::External),
            Origin::External,
        ),
        ("filter", AnswerOrigin::Filter, Origin::External),
        ("tool", AnswerOrigin::Held(Origin::Tool), Origin::Tool),
        ("model", AnswerOrigin::Held(Origin::Model), Origin::Model),
        ("loop", AnswerOrigin::Held(Origin::Loop), Origin::Loop),
        (
            "runtime",
            AnswerOrigin::Held(Origin::Runtime),
            Origin::Runtime,
        ),
        (
            "operator",
            AnswerOrigin::Held(Origin::Operator),
            Origin::Operator,
        ),
    ] {
        let line = format!(
            r#"{{"answer":{{"query":{{"columns":[],"rows":[],"more":false}},"origin":"{spelled}"}}}}"#
        );
        let Some(QueryAnswer::Answered {
            origin: Some(origin),
            ..
        }) = parse_query_answer(&line)
        else {
            panic!("not answered: {line}");
        };
        assert_eq!((origin, origin.recorded()), (mark, recorded), "{spelled}");
    }
    for reason in [
        "unknown-query",
        "parameters",
        "value-type",
        "interrupted",
        "bound",
        "engine",
    ] {
        let line = format!(r#"{{"answer":{{"query":{{"refused":"{reason}"}}}}}}"#);
        assert!(
            matches!(parse_query_answer(&line), Some(QueryAnswer::Refused(r)) if r == reason),
            "{line}"
        );
    }
    let past = format!(
        r#"{{"answer":{{"query":{{"columns":["v"],"rows":[["{}"]],"more":false}}}}}}"#,
        "x".repeat(QUERY_ANSWER_BOUND)
    );
    for malformed in [
        r#"{"answer":{"query":{"refused":"other"}}}"#,
        r#"{"answer":{"query":{"refused":"bound"},"origin":"model"}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false},"origin":null}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false},"origin":"nobody"}}"#,
        r#"{"answer":{"query":{"columns":["v"],"rows":[[1,2]],"more":false}}}"#,
        r#"{"answer":{"query":{"columns":["v"],"rows":[[1.5]],"more":false}}}"#,
        r#"{"answer":{"query":{"columns":[1],"rows":[],"more":false}}}"#,
        r#"{"answer":{"query":{"rows":[],"columns":[],"more":false}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false,"x":1}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false,"x":"f"}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false,"frame":null}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"frame":"f","more":false}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false,"frame":"f","x":1}}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":0}}}"#,
        r#"{"answer":{"query":null}}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false}},"x":1}"#,
        r#"{"answer":{"query":{"columns":[],"rows":[],"more":false},"query":{"refused":"bound"}}}"#,
        r#"{"answer":{"read":{"found":false}}}"#,
        past.as_str(),
    ] {
        assert!(parse_query_answer(malformed).is_none(), "{malformed}");
    }
}

/// **A full member frame reads**: the member's longest answer, a value at
/// `QUERY_ANSWER_BOUND` with the mark `external`, is a 65,322-octet line, read
/// here without its line feed as the seam's line wait hands it on, and a
/// value one byte longer is malformed (`weaver-coordinator-state-contract`
/// section 3). Perturbation: bound the value one byte short and the first
/// assertion fails.
#[test]
fn a_full_member_frame_reads_and_one_byte_more_does_not() {
    let (head, tail) = (r#"{"columns":["x"],"rows":[[""#, r#""]],"more":false}"#);
    let frame = |value_bytes: usize| {
        format!(
            r#"{{"answer":{{"query":{head}{}{tail},"origin":"external"}}}}"#,
            "c".repeat(value_bytes - head.len() - tail.len())
        )
    };
    let full = frame(QUERY_ANSWER_BOUND);
    assert_eq!(full.len() + 1, 65_322, "the line, its line feed included");
    assert!(matches!(
        parse_query_answer(&full),
        Some(QueryAnswer::Answered {
            origin: Some(AnswerOrigin::Held(weaver_trace::Origin::External)),
            ..
        })
    ));
    assert!(parse_query_answer(&frame(QUERY_ANSWER_BOUND + 1)).is_none());
}

/// **The `filtered` ask is spelled as the member parses it**, the line the
/// member's own parse test reads (`weaver-state`, `store/tests.rs`).
#[test]
fn the_filtered_ask_is_the_contracts_line() {
    assert_eq!(
        filtered_ask("r-1", 3, 0),
        "{\"ask\":\"filtered\",\"run\":\"r-1\",\"ordinal\":3,\"acknowledged\":0}\n"
    );
}

/// **The `filtered` answer reads into the record's own types**, from the lines
/// the member's own tests spell (`weaver-state`, `filter/tests.rs`): each
/// outcome by its number, a row by its key and a refusal by its reason, the
/// gap, and an answer for a run the member landed no line of.
///
/// Perturbation: read `through` as required, and the bare answer is malformed.
#[test]
fn the_filtered_answer_reads_into_the_records_types() {
    use weaver_trace::{RuleGap, RuleOutcome, RuleRefusal, RuleResult, Sequence};
    let outcome = |n: u64, rule: &str, result: RuleResult| RuleOutcome {
        n,
        sequence: Sequence(4),
        rule: rule.into(),
        result,
    };
    assert_eq!(
        FilteredAnswer::parse(concat!(
            r#"{"answer":{"filtered":{"ordinal":1,"through":5,"outcomes":["#,
            r#"{"n":1,"sequence":4,"rule":"chat_turns","row":7},"#,
            r#"{"n":2,"sequence":4,"rule":"d","refused":"type-mismatch"}]}}}"#,
            "\n"
        )),
        Some(FilteredAnswer {
            ordinal: 1,
            through: Some(Sequence(5)),
            outcomes: vec![
                outcome(1, "chat_turns", RuleResult::Row(7)),
                outcome(2, "d", RuleResult::Refused(RuleRefusal::TypeMismatch)),
            ],
            gap: None,
        })
    );
    let gapped = FilteredAnswer::parse(concat!(
        r#"{"answer":{"filtered":{"ordinal":3,"through":1033,"outcomes":[],"#,
        r#""gap":{"from_n":1025,"through_n":1027,"from_sequence":1030,"#,
        r#""through_sequence":1033,"landed":1,"refused":2}}}}"#
    ))
    .expect("parses");
    assert_eq!(
        gapped.gap,
        Some(RuleGap {
            from_n: 1025,
            through_n: 1027,
            from_sequence: Sequence(1030),
            through_sequence: Sequence(1033),
            landed: 1,
            refused: 2,
        })
    );
    assert_eq!(
        FilteredAnswer::parse(r#"{"answer":{"filtered":{"ordinal":9,"outcomes":[]}}}"#),
        Some(FilteredAnswer {
            ordinal: 9,
            through: None,
            outcomes: Vec::new(),
            gap: None,
        })
    );
    for (reason, refusal) in [
        ("missing-member", RuleRefusal::MissingMember),
        ("row-too-large", RuleRefusal::RowTooLarge),
        ("tables-full", RuleRefusal::TablesFull),
        ("landing-refused", RuleRefusal::LandingRefused),
    ] {
        let line = format!(
            r#"{{"answer":{{"filtered":{{"ordinal":1,"through":4,"outcomes":[{{"n":1,"sequence":4,"rule":"r","refused":"{reason}"}}]}}}}}}"#
        );
        let read = FilteredAnswer::parse(&line).expect("parses");
        assert_eq!(
            read.outcomes,
            [outcome(1, "r", RuleResult::Refused(refusal))]
        );
    }
}

/// **A `filtered` answer of any other shape is malformed**: a member missing,
/// extra, `null` or of another type, an outcome with both results or neither,
/// numbers that do not rise from 1, a gap whose counts are not its range, or
/// more outcomes than the member holds.
///
/// Perturbations: drop the order's check, the gap's sum or the count.
#[test]
fn a_filtered_answer_of_any_other_shape_is_malformed() {
    let body = |members: &str| format!(r#"{{"answer":{{"filtered":{{{members}}}}}}}"#);
    let of = |outcomes: &str| {
        body(&format!(
            r#""ordinal":1,"through":4,"outcomes":[{outcomes}]"#
        ))
    };
    let gap = |members: &str| body(&format!(r#""ordinal":1,"outcomes":[],"gap":{members}"#));
    let one = r#"{"n":1,"sequence":4,"rule":"r","row":7}"#;
    assert!(FilteredAnswer::parse(&of(one)).is_some());
    for malformed in [
        r#"{"answer":{"append":"landed"}}"#.to_string(),
        body(r#""outcomes":[]"#),
        body(r#""ordinal":1"#),
        body(r#""ordinal":"1","outcomes":[]"#),
        body(r#""ordinal":1,"through":null,"outcomes":[]"#),
        body(r#""ordinal":1,"through":"4","outcomes":[]"#),
        body(r#""ordinal":1,"outcomes":[],"gap":null"#),
        body(r#""ordinal":1,"outcomes":[],"more":1"#),
        of(r#"{"n":1,"sequence":4,"rule":"r"}"#),
        of(r#"{"n":1,"sequence":4,"rule":"r","row":7,"refused":"tables-full"}"#),
        of(r#"{"n":1,"sequence":4,"rule":"r","row":null}"#),
        of(r#"{"n":1,"sequence":4,"rule":"r","refused":"other"}"#),
        of(r#"{"n":0,"sequence":4,"rule":"r","row":7}"#),
        of(&format!("{one},{one}")),
        gap(
            r#"{"from_n":3,"through_n":4,"from_sequence":1,"through_sequence":2,"landed":1,"refused":0}"#,
        ),
        gap(
            r#"{"from_n":4,"through_n":3,"from_sequence":1,"through_sequence":2,"landed":0,"refused":0}"#,
        ),
        gap(r#"{"from_n":3,"through_n":3,"from_sequence":1,"through_sequence":2,"landed":1}"#),
    ] {
        assert_eq!(FilteredAnswer::parse(&malformed), None, "{malformed}");
    }
    let many = |count: u64| {
        let outcomes: Vec<String> = (1..=count)
            .map(|n| format!(r#"{{"n":{n},"sequence":4,"rule":"r","row":7}}"#))
            .collect();
        of(&outcomes.join(","))
    };
    assert!(FilteredAnswer::parse(&many(1024)).is_some());
    assert!(FilteredAnswer::parse(&many(1025)).is_none());
}

/// A scripted peer over `seam`: reads one line per step and writes what the
/// step says, and answers the lines it read.
fn scripted(theirs: UnixStream, steps: Vec<&'static str>) -> std::thread::JoinHandle<Vec<String>> {
    use std::io::BufRead;
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut writer = theirs;
        steps
            .into_iter()
            .map(|answer| {
                let mut line = String::new();
                reader.read_line(&mut line).expect("an ask");
                writer.write_all(answer.as_bytes()).expect("answers");
                line
            })
            .collect()
    })
}

/// **A `filtered` answer carrying another ordinal is dropped, and a miss
/// retires nothing** (`weaver-coordinator-Spec` section 4,
/// `state-management-spec-16` TF-RECORD): ask 1 misses its bound; the member
/// then sends ask 1's answer late, behind ask 2, and ask 2 reads past it to
/// its own.
///
/// Perturbations: retire the seam on the miss, and ask 2 answers nothing;
/// take whatever answer arrives, and ask 2 reads ask 1's.
#[test]
fn a_late_filtered_answer_is_dropped_by_its_ordinal_and_the_next_is_read() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    seam.filtered_answer_bound_ms = 100;
    let peer = scripted(
        theirs,
        vec![
            "",
            concat!(
                r#"{"answer":{"filtered":{"ordinal":1,"through":4,"outcomes":[]}}}"#,
                "\n",
                r#"{"answer":{"filtered":{"ordinal":2,"through":9,"outcomes":[]}}}"#,
                "\n"
            ),
        ],
    );
    assert_eq!(
        seam.ask_filtered("r-1", 1, 0),
        None,
        "silent past the bound"
    );
    seam.filtered_answer_bound_ms = ANSWER_BOUND_MS;
    let answer = seam.ask_filtered("r-1", 2, 0).expect("ask 2 is answered");
    assert_eq!(
        (answer.ordinal, answer.through),
        (2, Some(weaver_trace::Sequence(9)))
    );
    assert_eq!(peer.join().unwrap()[1], filtered_ask("r-1", 2, 0));
}

/// **The seam's one bound is two seconds** (`weaver-coordinator-Spec` section 4):
/// what a turn's next frame waits at most. Perturbation: give the ask another
/// bound, and this fails.
#[test]
fn the_filtered_asks_bound_is_the_small_asks() {
    let (ours, _theirs) = UnixStream::pair().expect("pair");
    assert_eq!(StateSeam::new(ours).filtered_answer_bound_ms, 2_000);
}

/// **A late `filtered` answer is dropped by its kind at every other ask**
/// (`weaver-coordinator-Spec` section 6): after a missed ask, the grants ask and
/// the snapshot's two legs each read past one to their own answer, though its
/// ordinal is the snapshot's own.
///
/// Perturbations: drop it at the small asks no longer, and the grants ask
/// misses and retires the seam; drop it at the snapshot no longer, and the
/// save point is not taken.
#[test]
fn a_late_filtered_answer_is_dropped_by_every_other_ask() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    seam.filtered_answer_bound_ms = 100;
    let peer = scripted(
        theirs,
        vec![
            "",
            concat!(
                r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#,
                "\n",
                r#"{"answer":{"grants":{"surface":["a"]}},"ordinal":1}"#,
                "\n"
            ),
            concat!(
                r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#,
                "\n",
                r#"{"answer":{"snapshot":{"ask":1,"save-point":"a","run":"r","sequence":1,"turn":1,"digest":"d","files":null}}}"#,
                "\n"
            ),
            concat!(
                r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#,
                "\n",
                r#"{"answer":{"finished":{"ask":1,"save-point":"a"}}}"#,
                "\n"
            ),
        ],
    );
    assert_eq!(seam.ask_filtered("r-1", 1, 0), None);
    assert_eq!(seam.ask_grants(), Some(vec!["a".to_string()]));
    assert_eq!(seam.ask_snapshot(None).expect("taken").stamp.digest, "d");
    peer.join().unwrap();
}

/// **A line that is no numbered answer retires the seam at the `filtered` ask
/// too** (`weaver-coordinator-Spec` section 4), and a retired seam sends nothing.
/// Perturbation: drop a malformed line as a late one, and the ask waits out
/// its bound and the seam stands.
#[test]
fn a_malformed_filtered_answer_retires_the_seam() {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = StateSeam::new(ours);
    let peer = scripted(theirs, vec!["{\"answer\":{\"filtered\":{}}}\n"]);
    let started = std::time::Instant::now();
    assert_eq!(seam.ask_filtered("r-1", 1, 0), None);
    assert!(started.elapsed() < std::time::Duration::from_millis(ANSWER_BOUND_MS));
    peer.join().unwrap();
    assert!(seam.dead);
    assert_eq!(seam.ask_filtered("r-1", 2, 0), None);
}

/// **An answer that names another list than the ask is a missed leg**, and
/// nothing is acknowledged, so the member publishes no save point that ties
/// the state to files of another moment. An answer or a `restored` lineage
/// without `files`, or with another shape, is no answer.
///
/// Perturbations: drop the comparison in `ask_snapshot`; take a missing
/// `files` for `null` in `named_files`.
#[test]
fn a_snapshot_naming_another_list_misses_the_answer_leg() {
    const LIST: &str = "5555555555555555555555555555555555555555555555555555555555555555";
    let answer = |files: &str| -> String {
        format!(
            concat!(
                r#"{{"answer":{{"snapshot":{{"ask":1,"save-point":"ab.save-point","run":"r-1","#,
                r#""sequence":41,"turn":2,"digest":"ab"{}}}}}}}"#,
                "\n",
                r#"{{"answer":{{"finished":{{"ask":1,"save-point":"ab.save-point"}}}}}}"#
            ),
            files
        )
    };
    let another = format!(r#","files":"{}""#, "6".repeat(64));
    for (asked, answered) in [
        (Some(LIST), r#","files":null"#.to_string()),
        (None, format!(r#","files":"{LIST}""#)),
        (Some(LIST), another),
        (None, String::new()),
        (None, r#","files":7"#.to_string()),
    ] {
        let (missed, sent) = exchange(&answer(&answered), &|seam| {
            seam.ask_snapshot(asked).err().map(|leg| format!("{leg:?}"))
        });
        assert_eq!(missed.as_deref(), Some("Answer"), "{asked:?} {answered}");
        assert!(!sent.contains("acknowledge"), "{sent}");
    }
    let (taken, sent) = exchange(&answer(&format!(r#","files":"{LIST}""#)), &|seam| {
        seam.ask_snapshot(Some(LIST))
            .ok()
            .and_then(|taken| taken.stamp.files)
    });
    assert_eq!(taken.as_deref(), Some(LIST));
    assert!(
        sent.starts_with(&format!(
            "{{\"ask\":{{\"snapshot\":{{\"ask\":1,\"files\":\"{LIST}\"}}}}}}"
        )),
        "{sent}"
    );
    let lineage = |files: &str| {
        parse_restored_answer(&format!(
            r#"{{"answer":{{"restored":{{"lineage":{{"digest":"ab","run":"r-1","sequence":41,"turn":2{files}}}}}}}}}"#
        ))
    };
    assert!(matches!(
        lineage(&format!(r#","files":"{LIST}""#)),
        Some((RestoredAnswer::Lineage(stamp), ..)) if stamp.files.as_deref() == Some(LIST)
    ));
    for files in ["", r#","files":"ab""#, r#","files":7"#] {
        assert!(lineage(files).is_none(), "{files}");
    }
}

/// **Many lines reach a member that reads slowly, whole and in order**, after
/// one announcement of their count, though the socket holds a small part of
/// them. **One that reads nothing retires the seam** within the bound.
///
/// Perturbations: take a full socket as a dead one; wait without a bound, and
/// this never ends.
#[test]
fn handed_lines_wait_for_a_slow_member_and_not_for_a_deaf_one() {
    let lines: String = (0..20_000)
        .map(|at| format!("{{\"line\":{at}}}\n"))
        .collect();
    let stream = format!("{{\"opener\":true}}\n{lines}{{}}\n");
    let handed = HandedLines::of(stream.as_bytes(), 20_000);
    assert_eq!(handed.text(), lines);
    let (ours, mut theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    ours.set_nonblocking(true).unwrap();
    let mut seam = StateSeam::new(ours);
    let member = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let mut read = String::new();
        theirs.read_to_string(&mut read).unwrap();
        read
    });
    assert!(seam.hand(&handed));
    drop(seam);
    assert_eq!(
        member.join().unwrap(),
        format!("{{\"landing\":{{\"count\":20000}}}}\n{lines}")
    );
    let (ours, _deaf) = std::os::unix::net::UnixStream::pair().unwrap();
    ours.set_nonblocking(true).unwrap();
    let mut seam = StateSeam::new(ours);
    seam.restored_answer_bound_ms = 50;
    assert!(!seam.hand(&handed));
    assert!(seam.ask_restored().is_none());
}

const NOTHING_WAITS: &str = r#"{"bytes":0,"count":0}"#;

/// **A `behind` ask's miss retires nothing**: the answer that came late is
/// dropped by its number, and by its kind at every other ask. A member that keeps
/// no changes file gives no figure.
///
/// Perturbations: retire the seam on the miss; take whatever number arrives; drop
/// it at the small asks no longer, and at the snapshot no longer.
#[test]
fn a_late_behind_answer_is_dropped_at_every_ask() {
    use std::io::BufRead as _;
    let (ours, theirs) = UnixStream::pair().expect("pair");
    let mut seam = StateSeam::new(ours);
    let answer = |ordinal: u64, bytes: u64| {
        format!(
            "{{\"answer\":{{\"behind\":{{\"ordinal\":{ordinal},\"changes\":{{\"bytes\":{bytes},\"count\":1}}}}}}}}\n"
        )
    };
    let late = answer(1, 1);
    let script: Vec<String> = vec![
        String::new(),
        format!("{late}{}", answer(2, 2)),
        format!("{late}{{\"answer\":{{\"grants\":{{\"surface\":[\"a\"]}}}},\"ordinal\":1}}\n"),
        format!("{late}{{\"answer\":{{\"filtered\":{{\"ordinal\":1,\"outcomes\":[]}}}}}}\n"),
        format!(
            "{late}{}\n",
            r#"{"answer":{"snapshot":{"ask":1,"save-point":"a","run":"r","sequence":1,"turn":1,"digest":"d","files":null}}}"#
        ),
        format!(
            "{}\n",
            r#"{"answer":{"finished":{"ask":1,"save-point":"a"}}}"#
        ),
        "{\"answer\":{\"behind\":{\"ordinal\":3}}}\n".to_string(),
    ];
    let peer = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clones"));
        let mut writer = theirs;
        let mut asks = Vec::new();
        for answer in script {
            let mut line = String::new();
            reader.read_line(&mut line).expect("an ask");
            writer.write_all(answer.as_bytes()).expect("answers");
            asks.push(line);
        }
        asks
    });
    assert_eq!(seam.ask_behind(), None, "silent past the bound");
    assert!(!seam.dead());
    assert_eq!(seam.ask_behind().expect("ask 2 is answered").bytes, 2);
    assert_eq!(seam.ask_grants(), Some(vec!["a".to_string()]));
    assert!(seam.ask_filtered("r-1", 1, 0).is_some());
    assert_eq!(seam.ask_snapshot(None).expect("taken").stamp.digest, "d");
    assert_eq!(seam.ask_behind(), None, "it keeps no file");
    assert!(!seam.dead());
    let asks = peer.join().unwrap();
    assert_eq!(asks[0], behind_ask(1));
    assert_eq!(asks[1], behind_ask(2));
}

/// **The `behind` answer is one shape.** Perturbation: admit unknown members, and
/// the third is read.
#[test]
fn the_behind_answer_is_one_shape() {
    let frame = |body: &str| format!(r#"{{"answer":{{"behind":{body}}}}}"#);
    let whole = frame(&format!(r#"{{"ordinal":1,"changes":{NOTHING_WAITS}}}"#));
    assert!(parse_behind_answer(&whole).expect("reads").1.is_some());
    for body in [
        r#"{"changes":{"bytes":0,"count":0}}"#,
        r#"{"ordinal":1,"changes":{"bytes":0}}"#,
        r#"{"ordinal":1,"changes":{"bytes":0,"count":0,"more":1}}"#,
        r#"{"ordinal":1,"more":1}"#,
    ] {
        assert_eq!(parse_behind_answer(&frame(body)), None, "{body}");
    }
}
