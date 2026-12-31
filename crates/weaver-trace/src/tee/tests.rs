use super::*;

mod carried;

const LINE: &str = concat!(
    r#"{"session":"alpha-1","run":"r-1","turn":"t-1","kind":"turn.closed","#,
    r#""sequence":"7","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","#,
    r#""payload":{"close":"clean","request":{"sampling":{"temperature":0.70}}}}"#
);

/// **A `save_point` line never crosses the tee**, under the default
/// election, under `all_kinds`, and under an election naming the kind,
/// per `weaver-trace-PRD` section 3. Perturbation: drop the kind check
/// from `distill` and the `all_kinds` case distills.
#[test]
fn a_save_point_never_crosses_the_tee() {
    const SAVE_POINT: &str = concat!(
        r#"{"session":"alpha-1","run":"r-1","kind":"save_point","sequence":"9","#,
        r#""subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","#,
        r#""payload":{"save_point":"ab","run":"r-1","sequence":8,"turn":1,"name":"ab.save-point"}}"#
    );
    assert!(distill(SAVE_POINT, &Election::default()).is_none());
    let naming = Election {
        all_kinds: true,
        keys: vec![ElectedKind {
            kind: "save_point".into(),
            paths: vec!["save_point".into()],
        }],
        carried: Vec::new(),
    };
    assert!(distill(SAVE_POINT, &naming).is_none());
    assert!(distill(LINE, &naming).is_some(), "other kinds still cross");
}

/// **An `admin.act` line never crosses the tee**, under the default
/// election, under `all_kinds`, and under an election naming the kind, per
/// `weaver-trace-Spec` sections 3 and 11: it is admin's record of the agent,
/// which the agent's loop must never read back. Perturbation: drop the kind
/// check from `distill` and the `all_kinds` case distills.
#[test]
fn an_admin_act_never_crosses_the_tee() {
    const ADMIN_ACT: &str = concat!(
        r#"{"session":"alpha-1","run":"r-1","kind":"admin.act","sequence":"1","#,
        r#""subsystem":"admin","causal_parent":"0","wall_ms":1,"monotonic_ns":"2","#,
        r#""payload":{"act":"0123456789abcdef","verb":"load","uid":1000}}"#
    );
    assert!(distill(ADMIN_ACT, &Election::default()).is_none());
    let naming = Election {
        all_kinds: true,
        keys: vec![ElectedKind {
            kind: "admin.act".into(),
            paths: vec!["uid".into()],
        }],
        carried: Vec::new(),
    };
    assert!(distill(ADMIN_ACT, &naming).is_none());
    assert!(distill(LINE, &naming).is_some(), "other kinds still cross");
}

/// **A `tool.files` line never crosses the tee**, under the default election,
/// under `all_kinds`, and under an election naming the kind
/// (`weaver-gate-shell-con-contract` section 3). Perturbation: drop the kind check
/// from `distill` and the `all_kinds` case distills.
#[test]
fn a_calls_file_list_never_crosses_the_tee() {
    const FILES: &str = concat!(
        r#"{"session":"alpha-1","run":"r-1","turn":"t-1","kind":"tool.files","sequence":"4","#,
        r#""subsystem":"gate","wall_ms":1,"monotonic_ns":"2","#,
        r#""payload":{"id":"0000000000000001","count":0,"exchange":{}}}"#
    );
    assert!(distill(FILES, &Election::default()).is_none());
    let naming = Election {
        all_kinds: true,
        keys: vec![ElectedKind {
            kind: "tool.files".into(),
            paths: vec!["count".into()],
        }],
        carried: Vec::new(),
    };
    assert!(distill(FILES, &naming).is_none());
    assert!(distill(LINE, &naming).is_some(), "other kinds still cross");
}

/// The default election: the envelope of every kind and nothing more.
/// The frame carries the five, spelled as the canonical form spelled
/// them, and an empty pairs object.
#[test]
fn the_default_election_is_the_envelope_of_every_kind() {
    let frame = distill(LINE, &Election::default()).expect("distills");
    assert_eq!(
        frame,
        concat!(
            r#"{"envelope":{"session":"alpha-1","run":"r-1","turn":"t-1","#,
            r#""kind":"turn.closed","sequence":"7"},"pairs":{}}"#,
            "\n"
        )
    );
}

/// An elected payload key path crosses with the value the canonical
/// JSON held at it, byte for byte, nesting included, and a path the
/// payload does not hold is simply absent. The temperature is spelled
/// `0.70`, which a re-rendering would collapse to `0.7`, so the
/// byte-comparison below is what holds the projection to splicing.
#[test]
fn elected_paths_cross_verbatim_and_misses_cost_nothing() {
    let election = Election {
        all_kinds: true,
        keys: vec![ElectedKind {
            kind: "turn.closed".into(),
            paths: vec![
                "close".into(),
                "request.sampling".into(),
                "absent.path".into(),
            ],
        }],
        carried: Vec::new(),
    };
    let frame = distill(LINE, &election).expect("distills");
    assert!(frame.contains(r#""close":"clean""#), "{frame}");
    assert!(
        frame.contains(r#""request.sampling":{"temperature":0.70}"#),
        "{frame}"
    );
    assert!(!frame.contains("absent"), "{frame}");
}

/// With `all_kinds` down, a kind the election does not name does not
/// cross at all, and costs nothing.
#[test]
fn an_unelected_kind_is_not_distilled() {
    let election = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "turn.started".into(),
            paths: Vec::new(),
        }],
        carried: Vec::new(),
    };
    assert!(distill(LINE, &election).is_none());
}

/// The sequence crosses as the canonical form spells it, a string. A
/// line spelling it as a number is not the canonical form and is not
/// distilled, which is the pin the first live stand was missing.
#[test]
fn a_numeric_sequence_is_refused() {
    let line = r#"{"session":"s","run":"r","kind":"load","sequence":0,"wall_ms":1}"#;
    assert!(distill(line, &Election::default()).is_none());
}

/// An identity string carrying a JSON escape still distills: the
/// session's spelling is the operator's, and a borrowed-only parse
/// would refuse it.
#[test]
fn an_escaped_identity_still_distills() {
    let line = r#"{"session":"s\"x","run":"r","kind":"load","sequence":"0"}"#;
    let frame = distill(line, &Election::default()).expect("distills");
    assert!(frame.contains(r#""session":"s\"x""#), "{frame}");
}

/// A turnless event distills without a turn member, mirroring the
/// canonical form's own omission.
#[test]
fn the_seated_prefix_distills_whole_under_every_election() {
    // **Perturbation:** consult the election before the prefix arm and
    // the narrowed election below refuses the line, or drop the
    // turnless condition and the turned line distills too.
    const PREFIX: &str = concat!(
        r#"{"session":"alpha-1","run":"r-1","kind":"message.system","#,
        r#""sequence":"3","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","#,
        r#""payload":{"role":"system","content":[{"type":"text","text":"You are Karl."}]}}"#
    );
    let narrowed = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "turn.closed".into(),
            paths: vec![],
        }],
        carried: Vec::new(),
    };
    let frame = distill(PREFIX, &narrowed).expect("the prefix crosses");
    assert_eq!(
        frame,
        concat!(
            r#"{"envelope":{"session":"alpha-1","run":"r-1","kind":"message.system","#,
            r#""sequence":"3"},"pairs":{"content":[{"type":"text","text":"You are Karl."}],"#,
            r#""role":"system"}}"#,
            "\n"
        ),
        "one pair per top-level member, the value verbatim, under an election naming no such kind"
    );
    let turned = PREFIX.replace(r#""run":"r-1","#, r#""run":"r-1","turn":"t-1","#);
    assert!(
        distill(&turned, &narrowed).is_none(),
        "a system message inside a turn is the election's to keep or drop"
    );
}

/// **A restored message distills whole under every election**, as the
/// seated prefix does (#697): it is the conversation a branch's run opened
/// under, and a restore from the branch rebuilds it from what custody
/// holds.
///
/// Perturbation: drop `message.restored` from the whole-distill arm and
/// the narrowed election below refuses the line.
#[test]
fn a_restored_message_distills_whole_under_every_election() {
    const RESTORED: &str = concat!(
        r#"{"session":"alpha-2","run":"r-1","kind":"message.restored","#,
        r#""sequence":"4","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"3","#,
        r#""payload":{"role":"user","content":[{"type":"text","text":"inherited"}]}}"#
    );
    let narrowed = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "turn.closed".into(),
            paths: vec![],
        }],
        carried: Vec::new(),
    };
    let frame = distill(RESTORED, &narrowed).expect("the restored message crosses");
    assert_eq!(
        frame,
        concat!(
            r#"{"envelope":{"session":"alpha-2","run":"r-1","kind":"message.restored","#,
            r#""sequence":"4"},"pairs":{"content":[{"type":"text","text":"inherited"}],"#,
            r#""role":"user"}}"#,
            "\n"
        ),
        "one pair per top-level member under an election naming no such kind"
    );
}

#[test]
fn a_turnless_event_stays_turnless() {
    let line = r#"{"session":"s","run":"r","kind":"run.load","sequence":"0","wall_ms":1}"#;
    let frame = distill(line, &Election::default()).expect("distills");
    assert!(!frame.contains("turn"), "{frame}");
}

/// A `state.write` line as the recorder renders it: the value's members out
/// of sorted order and a large negative integer, so a re-rendering shows.
const WRITE: &str = concat!(
    r#"{"session":"alpha-1","run":"r-1","turn":"t-2","kind":"state.write","#,
    r#""sequence":"11","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","#,
    r#""payload":{"key":"plan","value":{"z":1,"a":-9223372036854775808,"s":"\u0001"}}}"#
);

/// The frame every election gives the write above: the envelope whole and
/// both pairs, each the member's canonical JSON as it stands.
const WRITE_FRAME: &str = concat!(
    r#"{"envelope":{"session":"alpha-1","run":"r-1","turn":"t-2","#,
    r#""kind":"state.write","sequence":"11"},"pairs":{"key":"plan","#,
    r#""value":{"z":1,"a":-9223372036854775808,"s":"\u0001"}}}"#,
    "\n"
);

/// **A `state.write` line distills whole under every election**, per
/// `weaver-trace-Spec` section 11 as of the loop contract's version 3: under
/// an election that names no kind (`all_kinds` false, `keys` empty), under
/// one that names the kind with no paths, under one that names other kinds
/// only, and under the default, the frame carries `key` and `value` verbatim.
///
/// Perturbations: drop `state.write` from the whole-distill arm, or consult
/// the election before it, and the election naming nothing refuses the line
/// and the kind named with no paths carries no pairs.
#[test]
fn a_state_write_distills_whole_under_every_election() {
    let naming_nothing = Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let naming_it_bare = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "state.write".into(),
            paths: Vec::new(),
        }],
        carried: Vec::new(),
    };
    let naming_others = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "turn.closed".into(),
            paths: vec!["close".into()],
        }],
        carried: Vec::new(),
    };
    for (election, what) in [
        (&naming_nothing, "an election naming no kind"),
        (&naming_it_bare, "the kind named with no paths"),
        (&naming_others, "other kinds named only"),
        (&Election::default(), "the default"),
    ] {
        assert_eq!(
            distill(WRITE, election).as_deref(),
            Some(WRITE_FRAME),
            "{what}"
        );
    }
    assert!(
        distill(LINE, &naming_nothing).is_none(),
        "the floor is the write's alone"
    );
}

/// A pair whose send buffer from `ours` is full, the peer having read
/// nothing: the next write from `ours` cannot complete until the peer reads.
fn filled_pair() -> (UnixStream, UnixStream) {
    let (ours, theirs) = UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let junk = [b'x'; 4096];
    loop {
        match (&ours).write(&junk) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) => panic!("filling the buffer: {error}"),
        }
    }
    ours.set_nonblocking(false).expect("blocking");
    (ours, theirs)
}

fn laid() -> LaidSchema {
    LaidSchema {
        sha256: "ab".repeat(32),
        bytes: "[tables.notes]\nkey = \"id\"\n".into(),
    }
}

/// **The opener carries the laid schema where one rides, and none
/// otherwise** (`weaver-trace-Spec` section 11): `schema` holds exactly
/// `sha256` and `bytes`, the bytes one JSON string, and an opener with no
/// schema has no member, never null.
///
/// Perturbation: drop `skip_serializing_if` from the opener's `schema`, and
/// the opener with none carries `"schema":null`.
#[test]
fn the_opener_carries_the_laid_schema_where_one_rides() {
    let schema = laid();
    let frame = opener("s-1", &Election::default(), Some(&schema));
    assert!(frame.ends_with('\n'));
    let value: serde_json::Value = serde_json::from_str(frame.trim_end()).expect("parses");
    assert_eq!(
        value["schema"],
        serde_json::json!({"sha256": schema.sha256, "bytes": schema.bytes})
    );
    let none = opener("s-1", &Election::default(), None);
    let value: serde_json::Value = serde_json::from_str(none.trim_end()).expect("parses");
    assert!(value.get("schema").is_none(), "{value}");
}

/// **The opener is sent blocking** (`weaver-trace-Spec` section 11): with the
/// peer's buffer full, `open` waits for the peer to read rather than answer
/// short, and the whole opener reaches it after what was queued.
///
/// Perturbation: set the channel nonblocking before the opener's send, and
/// `open` fails at once.
#[test]
fn the_opener_waits_for_a_peer_with_no_room() {
    assert_eq!(OPENER_SEND_TIMEOUT, std::time::Duration::from_secs(10));
    let (ours, theirs) = filled_pair();
    let reader = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let mut held = Vec::new();
        std::io::Read::read_to_end(&mut &theirs, &mut held).expect("reads");
        held
    });
    let schema = laid();
    let frame = opener("s-1", &Election::default(), Some(&schema));
    let tee = Tee::open(ours, "s-1".into(), Election::default(), Some(schema)).expect("opens");
    drop(tee);
    let held = reader.join().expect("the reader ends");
    assert!(held.ends_with(frame.as_bytes()), "the whole opener crossed");
}

/// **The send timeout bounds each wait for room, not the whole send**
/// (`weaver-trace-Spec` section 11): an opener larger than the peer's buffer,
/// sent to a peer that reads a little at a time, crosses whole though the
/// send outlasts the timeout, shortened here, many times over.
///
/// Perturbation: bound the whole send by one deadline, and `open` fails here.
#[test]
fn a_peer_that_keeps_reading_keeps_the_opener_going() {
    let (ours, theirs) = filled_pair();
    let timeout = std::time::Duration::from_millis(200);
    let reader = std::thread::spawn(move || {
        let mut held = Vec::new();
        let mut buffer = [0u8; 16384];
        loop {
            std::thread::sleep(std::time::Duration::from_millis(10));
            match std::io::Read::read(&mut &theirs, &mut buffer) {
                Ok(0) => break,
                Ok(read) => held.extend_from_slice(&buffer[..read]),
                Err(error) => panic!("the peer's read: {error}"),
            }
        }
        held
    });
    let schema = LaidSchema {
        sha256: "ab".repeat(32),
        bytes: "#".repeat(1 << 20),
    };
    let frame = opener("s-1", &Election::default(), Some(&schema));
    OPENER_SEND_TIMEOUT_IN_TEST.with(|bound| bound.set(Some(timeout)));
    let started = std::time::Instant::now();
    let opened = Tee::open(ours, "s-1".into(), Election::default(), Some(schema));
    let took = started.elapsed();
    OPENER_SEND_TIMEOUT_IN_TEST.with(|bound| bound.set(None));
    let tee = opened.expect("a peer that keeps reading is waited on");
    assert!(
        took > timeout * 2,
        "the send outlasted its timeout: {took:?}"
    );
    drop(tee);
    let held = reader.join().expect("the reader ends");
    assert!(held.ends_with(frame.as_bytes()), "the whole opener crossed");
}

/// **A send that times out shuts the channel down for both directions**
/// (`weaver-trace-Spec` section 11): with the peer reading nothing, `open`
/// fails once the send timeout passes, shortened here, and a clone of the
/// descriptor held elsewhere, as the harness's state seam holds one, meets
/// the end: the peer reads to its end, and the clone can no longer write.
///
/// Perturbations, each watched to fail: drop the shutdown, and the peer's
/// read waits out its own bound; drop the send timeout, and `open` never
/// returns.
#[test]
fn an_opener_that_times_out_shuts_the_channel_down() {
    let (ours, theirs) = filled_pair();
    let kept = ours.try_clone().expect("a clone, as the state seam's");
    OPENER_SEND_TIMEOUT_IN_TEST.with(|timeout| {
        timeout.set(Some(std::time::Duration::from_millis(200)));
    });
    let started = std::time::Instant::now();
    let opened = Tee::open(ours, "s-1".into(), Election::default(), Some(laid()));
    OPENER_SEND_TIMEOUT_IN_TEST.with(|timeout| timeout.set(None));
    assert!(opened.is_err(), "the send timed out");
    assert!(started.elapsed() >= std::time::Duration::from_millis(200));
    theirs
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .expect("a read bound");
    let mut buffer = [0u8; 65536];
    loop {
        match std::io::Read::read(&mut &theirs, &mut buffer) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => panic!("the peer never met the end: {error}"),
        }
    }
    assert!((&kept).write(b"x").is_err(), "the clone met the end too");
}

/// An election that names no kind: nothing crosses by it.
fn naming_nothing() -> Election {
    Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    }
}

/// A canonical line of `kind` with `payload`, turned where `turn` is given.
fn line_of(kind: &str, turn: Option<&str>, payload: &str) -> String {
    let turn = turn.map_or(String::new(), |t| format!(r#""turn":"{t}","#));
    format!(
        concat!(
            r#"{{"session":"s","run":"r",{}"kind":"{}","sequence":"4","#,
            r#""subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","payload":{}}}"#
        ),
        turn, kind, payload
    )
}

/// The frame of `kind` with `pairs`, turned where `turn` is given.
fn frame_of(kind: &str, turn: Option<&str>, pairs: &str) -> String {
    let turn = turn.map_or(String::new(), |t| format!(r#""turn":"{t}","#));
    format!(
        r#"{{"envelope":{{"session":"s","run":"r",{turn}"kind":"{kind}","sequence":"4"}},"pairs":{pairs}}}{}"#,
        "\n"
    )
}

/// **Every change of state's line distills whole under every election**: a
/// `state.clear`, a `state.append`, a `state.change`, a `state.remove` and a
/// `conversation.set`, per `weaver-trace-Spec` section 11: one pair
/// per top-level member, each its canonical JSON as it stands.
///
/// Perturbation: drop any of the five from the whole-distill arm and its line
/// under the election naming nothing is not distilled.
#[test]
fn the_changes_of_state_distill_whole_under_every_election() {
    let all = Election {
        all_kinds: true,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    for (kind, turn, payload, pairs) in [
        (
            "state.clear",
            None,
            r#"{"tables":["routes"]}"#,
            r#"{"tables":["routes"]}"#,
        ),
        (
            "state.append",
            Some("t-1"),
            r#"{"table":"ledger","append":"note","values":{"b":1,"a":2},"origin":"external"}"#,
            r#"{"append":"note","origin":"external","table":"ledger","values":{"b":1,"a":2}}"#,
        ),
        (
            "state.change",
            Some("t-1"),
            r#"{"table":"notes","write":"change_note","values":{"id":7,"note":"b"},"before":{"id":7,"note":"a"},"origin":"loop"}"#,
            r#"{"before":{"id":7,"note":"a"},"origin":"loop","table":"notes","values":{"id":7,"note":"b"},"write":"change_note"}"#,
        ),
        (
            "state.remove",
            Some("t-1"),
            r#"{"table":"notes","write":"remove_note","values":{"id":7},"before":{"id":7,"note":"a"},"origin":"loop"}"#,
            r#"{"before":{"id":7,"note":"a"},"origin":"loop","table":"notes","values":{"id":7},"write":"remove_note"}"#,
        ),
        (
            "conversation.set",
            None,
            r#"{"channel":2,"conversation":null,"uid":0}"#,
            r#"{"channel":2,"conversation":null,"uid":0}"#,
        ),
    ] {
        let line = line_of(kind, turn, payload);
        for election in [&naming_nothing(), &all] {
            assert_eq!(
                distill(&line, election),
                Some(frame_of(kind, turn, pairs)),
                "{kind}"
            );
        }
    }
}

/// **A `turn.started` line carries its `source`, `loop` and `conversation`
/// under every election**, per section 11, `null` as it stands, and the
/// election adds the paths it names; one that holds none of the three crosses
/// by the election alone.
///
/// Perturbations: drop the three-member floor and the line under the election
/// naming nothing is not distilled; let the floor admit a line holding none of
/// them and the bare one crosses.
#[test]
fn a_turn_started_carries_its_keys_under_every_election() {
    let keyed = line_of(
        "turn.started",
        Some("t-1"),
        r#"{"request":"hi","source":{"dialer":5,"groups":[],"route":0},"loop":"gate","conversation":null}"#,
    );
    let keys = r#""conversation":null,"loop":"gate","source":{"dialer":5,"groups":[],"route":0}"#;
    assert_eq!(
        distill(&keyed, &naming_nothing()),
        Some(frame_of(
            "turn.started",
            Some("t-1"),
            &format!("{{{keys}}}")
        ))
    );
    let naming_request = Election {
        all_kinds: false,
        keys: vec![ElectedKind {
            kind: "turn.started".into(),
            paths: vec!["request".into()],
        }],
        carried: Vec::new(),
    };
    assert_eq!(
        distill(&keyed, &naming_request),
        Some(frame_of(
            "turn.started",
            Some("t-1"),
            concat!(
                r#"{"conversation":null,"loop":"gate","request":"hi","#,
                r#""source":{"dialer":5,"groups":[],"route":0}}"#
            )
        ))
    );
    let bare = line_of("turn.started", Some("t-1"), r#"{"request":"hi"}"#);
    assert_eq!(distill(&bare, &naming_nothing()), None);
    assert_eq!(
        distill(&bare, &Election::default()),
        Some(frame_of("turn.started", Some("t-1"), "{}"))
    );
}

/// **A `turn.path` and a `match` line cross by the election as their
/// envelopes only**, per section 11: under `all_kinds` and under an election
/// naming their paths they carry no pair, and under an election naming neither
/// they do not cross, the turnless `answer_dropped` included.
///
/// Perturbation: drop the envelope-only rule and the election naming paths
/// carries them.
#[test]
fn a_turn_path_and_a_match_cross_as_envelopes_only() {
    let all = Election {
        all_kinds: true,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    for (kind, turn, payload) in [
        (
            "turn.path",
            Some("t-1"),
            r#"{"state":"held","by":"hold","risky":[],"hold_ms":5,"deadline_ns":"7","deadline_wall_ms":6}"#,
        ),
        (
            "turn.path",
            None,
            r#"{"state":"answer_dropped","of_turn":"t-1","of_sequence":"3"}"#,
        ),
        (
            "match",
            Some("t-1"),
            r#"{"state":"no_match","side":"gate_input","at":0,"text":"hi","hop":0,"started_ns":"1"}"#,
        ),
    ] {
        let line = line_of(kind, turn, payload);
        let naming_paths = Election {
            all_kinds: false,
            keys: vec![ElectedKind {
                kind: kind.into(),
                paths: vec!["state".into(), "text".into(), "by".into()],
            }],
            carried: Vec::new(),
        };
        for election in [&all, &naming_paths] {
            assert_eq!(
                distill(&line, election),
                Some(frame_of(kind, turn, "{}")),
                "{kind}"
            );
        }
        assert_eq!(distill(&line, &naming_nothing()), None, "{kind}");
    }
}
