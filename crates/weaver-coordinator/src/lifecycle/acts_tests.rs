//! Test-only: admin's queued act records handed on the enter, per
//! `weaver-coordinator-Spec` section 6.1 and `weaver-admin-coordinator-contract`
//! section 3 (the operator's word of 2026-12-11): judged before `load`, one
//! turnless `admin.act` per record directly after it, and `Ready` only once
//! the sink took them.

use super::seeding::{
    ADA, ReadBack, every_seal, kinds, memfd_holding, seed_handing, seeding_payload,
};
use super::*;
use weaver_types::admin_act::{AdminActRecord, HANDED_ACTS_BYTES};

/// One act record, its `act` and `verb` the caller's.
pub(super) fn record(act: &str, verb: &str) -> AdminActRecord {
    AdminActRecord {
        act: act.into(),
        verb: verb.into(),
        command: format!("weaver-admin {verb} alpha"),
        uid: 0,
        inputs: Vec::new(),
        answer: Some("ok".into()),
        refused: None,
        run: None,
        save_point: None,
        started_wall_ms: 1_795_651_200_000,
        ended_wall_ms: 1_795_651_200_250,
        started_monotonic_ns: "1000".into(),
        ended_monotonic_ns: "250001000".into(),
        boot: "0123abcd-4567-89ab-cdef-0123456789ab".into(),
    }
}

/// The canonical form of `records`: each one's rendering and a line feed.
pub(super) fn canonical(records: &[AdminActRecord]) -> String {
    records
        .iter()
        .map(|r| format!("{}\n", r.render()))
        .collect()
}

pub(super) fn named(bytes: &[u8], count: u64) -> weaver_types::HandedActs {
    use sha2::Digest as _;
    weaver_types::HandedActs {
        sha256: format!("{:x}", sha2::Sha256::digest(bytes)),
        count,
    }
}

/// A prompt-form seed's payload naming `bytes`' digest and `count` as acts.
fn handing_payload(bytes: &[u8], count: u64) -> weaver_types::EnterPayload {
    let mut payload = seeding_payload(ADA);
    payload.acts = Some(named(bytes, count));
    payload
}

fn two() -> Vec<AdminActRecord> {
    vec![
        record("0123456789abcdef", "install-loop"),
        record("fedcba9876543210", "load"),
    ]
}

/// **A `Seeding` enter records admin's acts directly after `load`**
/// (`weaver-coordinator-Spec` section 6.1): one turnless `admin.act` per record
/// in the memfd's order, before the prompt's `message.system`, each with
/// `subsystem` `admin`, `causal_parent` the `load`'s sequence, and the record
/// as its payload; the run then answers `Ready` and leaves as any seed does.
///
/// Perturbations, each watched to fail: author the acts after the prompt and
/// the order breaks; leave `causal_parent` unset and it is absent; reverse the
/// records and the first `act` differs.
#[test]
fn a_seeding_enter_records_its_acts_directly_after_load() {
    let records = two();
    let form = canonical(&records);
    let seeded = seed_handing(
        handing_payload(form.as_bytes(), 2),
        true,
        None,
        Some(memfd_holding(form.as_bytes(), every_seal())),
        ReadBack::Honest,
    );
    assert_eq!(seeded.refusal, None, "the enter stood");
    assert!(seeded.left.is_some(), "the leave answered");
    let kinds = kinds(&seeded.events);
    assert_eq!(
        kinds[..4],
        ["load", "admin.act", "admin.act", "message.system"],
        "{kinds:?}"
    );
    let load = &seeded.events[0];
    for (event, expected) in seeded.events[1..3].iter().zip(&records) {
        assert!(event.get("turn").is_none(), "turnless: {event}");
        assert_eq!(event["subsystem"], "admin", "{event}");
        assert_eq!(event["causal_parent"], load["sequence"], "{event}");
        let carried: AdminActRecord =
            serde_json::from_value(event["payload"].clone()).expect("the payload is a record");
        assert_eq!(&carried, expected);
    }
    assert!(
        !seeded.member.iter().any(|line| line.contains("admin.act")),
        "no act record crossed the tee"
    );
}

/// **A handed memfd is judged before `load`** (`weaver-coordinator-Spec` section
/// 6.1): no memfd, a count of 0 or 257, bytes that digest otherwise, a count
/// otherwise, a record the floor's judgment refuses, a record spelled other
/// than the floor renders it, bytes with no closing line feed, and a memfd
/// lacking any one of its four seals each refuse `Malformed` with nothing on
/// the record.
///
/// Perturbations, each watched to fail: drop the count bounds, the digest
/// check, the record judgment, the canonical spelling check, the closing line
/// feed check or the seal check.
#[test]
fn a_handed_acts_memfd_is_judged_before_load() {
    use nix::fcntl::SealFlag;
    let form = canonical(&two());
    let broken = canonical(&[record("not-hex-at-all!!", "load")]);
    let loose = format!("{}\n", two()[0].render().replacen(':', ": ", 1));
    let open = form.trim_end_matches('\n').to_string();
    let sealed = |bytes: &str| Some(memfd_holding(bytes.as_bytes(), every_seal()));
    let mut cases: Vec<(&str, weaver_types::EnterPayload, Option<OwnedFd>)> = vec![
        ("no memfd", handing_payload(form.as_bytes(), 2), None),
        ("a count of 0", handing_payload(b"", 0), sealed("")),
        (
            "a count of 257",
            handing_payload(form.as_bytes(), 257),
            sealed(&form),
        ),
        (
            "a digest otherwise",
            handing_payload(b"other", 2),
            sealed(&form),
        ),
        (
            "a count otherwise",
            handing_payload(form.as_bytes(), 1),
            sealed(&form),
        ),
        (
            "a record the judgment refuses",
            handing_payload(broken.as_bytes(), 1),
            sealed(&broken),
        ),
        (
            "a record spelled otherwise",
            handing_payload(loose.as_bytes(), 1),
            sealed(&loose),
        ),
        (
            "no closing line feed",
            handing_payload(open.as_bytes(), 2),
            sealed(&open),
        ),
    ];
    for (name, missing) in [
        ("no write seal", SealFlag::F_SEAL_WRITE),
        ("no grow seal", SealFlag::F_SEAL_GROW),
        ("no shrink seal", SealFlag::F_SEAL_SHRINK),
        ("no seal seal", SealFlag::F_SEAL_SEAL),
    ] {
        cases.push((
            name,
            handing_payload(form.as_bytes(), 2),
            Some(memfd_holding(form.as_bytes(), every_seal() - missing)),
        ));
    }
    for (name, payload, memfd) in cases {
        let seeded = seed_handing(payload, true, None, memfd, ReadBack::Honest);
        assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed), "{name}");
        assert!(seeded.events.is_empty(), "{name}: nothing recorded");
    }
}

/// **A memfd past 1,048,832 bytes is refused by its size before it is read**
/// (`weaver-coordinator-Spec` section 6.1), and a count past 256 before the
/// memfd is touched at all: the refusal names the bound, not the digest.
///
/// Perturbation: drop the size bound and the oversized memfd's refusal names
/// its digest instead; drop the count bound and the 257's names its digest.
#[test]
fn the_acts_memfd_is_bounded_before_it_is_read() {
    let over = vec![b' '; HANDED_ACTS_BYTES as usize + 1];
    let why = judge_acts_memfd(&memfd_holding(&over, every_seal()), &named(&over, 2))
        .expect_err("refused");
    assert!(why.contains("past its bound of 1048832"), "{why}");
    let why =
        judge_acts_memfd(&memfd_holding(b"", every_seal()), &named(b"", 257)).expect_err("refused");
    assert!(why.contains("outside 1 to 256"), "{why}");
}

/// **A diagnostic enter naming `acts` is refused before anything**
/// (`weaver-coordinator-Spec` section 6.1), even where a memfd that would judge
/// is handed: a diagnostic run authors no `load`. The same enter naming none
/// goes past the judgment to its record.
///
/// Perturbation: drop the binding check and the diagnostic enter goes on.
#[test]
fn a_diagnostic_enter_naming_acts_is_refused() {
    let form = canonical(&two());
    for naming in [true, false] {
        let dir = crate::scratch::dir(format!(
            "weaver-acts-diagnostic-{}-{naming}",
            std::process::id()
        ));
        let sink_path = dir.join("trace.ndjson");
        let sink = crate::scratch::mirrored_sink(&sink_path);
        let mut harness = loop_harness(&dir, None);
        let mut payload = loop_enter(weaver_types::EnterBinding::Diagnostic, None);
        assert!(payload.well_formed());
        let memfd = naming.then(|| {
            payload.acts = Some(named(form.as_bytes(), 2));
            memfd_holding(form.as_bytes(), every_seal())
        });
        let handed = Handed {
            acts: memfd,
            ..Handed::default()
        };
        let entered = harness.enter_handed(payload, Some(sink), handed);
        let refused_malformed = matches!(
            entered,
            Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed))
        );
        assert_eq!(refused_malformed, naming, "naming acts: {naming}");
        if naming {
            let held = crate::scratch::read_sink(&sink_path).expect("reads");
            assert!(held.is_empty(), "nothing recorded: {held}");
        }
        drop(entered);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// **A serving enter records admin's acts directly after `load`** too
/// (`weaver-coordinator-Spec` section 6.1), each payload the floor's rendering
/// byte for byte, before the enter goes on to the SPU's fork, which refuses
/// here since no SPU binary stands.
///
/// Perturbation: author the acts only under `Seeding` and the serving record
/// holds none.
#[test]
fn a_serving_enter_records_its_acts_directly_after_load() {
    let records = two();
    let form = canonical(&records);
    let dir = crate::scratch::dir(format!("weaver-acts-serving-{}", std::process::id()));
    let sink_path = dir.join("trace.ndjson");
    let sink = crate::scratch::mirrored_sink(&sink_path);
    let mut harness = loop_harness(&dir, some_launch());
    let mut payload = loop_enter(serving_binding(), Some(election()));
    payload.acts = Some(named(form.as_bytes(), 2));
    let entered = harness.enter_handed(
        payload,
        Some(sink),
        Handed {
            acts: Some(memfd_holding(form.as_bytes(), every_seal())),
            ..Handed::default()
        },
    );
    assert!(
        matches!(entered, Err(EnterFailure::AfterLoad(..))),
        "refused at the SPU's fork, after the load"
    );
    drop(entered);
    let held = crate::scratch::read_sink(&sink_path).expect("the sink");
    let lines: Vec<&str> = held.lines().collect();
    assert!(lines[0].contains(r#""kind":"load""#), "{}", lines[0]);
    for (line, record) in lines[1..3].iter().zip(&records) {
        assert!(line.contains(r#""kind":"admin.act""#), "{line}");
        assert!(
            line.contains(&format!(r#""payload":{}}}"#, record.render())),
            "{line}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A replay's stream of one turn under the enter's session, and the enter's
/// naming of it.
fn stream_of_one_turn() -> (String, weaver_types::replay_stream::EnterReplay) {
    use weaver_types::replay_stream::{EnterReplay, REPLAY_ELECTION, ReplaySource};
    let session = loop_enter(weaver_types::EnterBinding::Diagnostic, None)
        .session
        .0;
    let keys: Vec<serde_json::Value> = REPLAY_ELECTION
        .iter()
        .map(|(kind, paths)| serde_json::json!({"kind": kind, "paths": paths}))
        .collect();
    let event = |run: &str, turn: Option<&str>, kind: &str, pairs: serde_json::Value| {
        let mut envelope =
            serde_json::json!({"session": session, "run": run, "kind": kind, "sequence": "3"});
        if let Some(turn) = turn {
            envelope["turn"] = turn.into();
        }
        serde_json::json!({"envelope": envelope, "pairs": pairs})
    };
    let prompt = |run: &str, text: &str| {
        event(
            run,
            None,
            "message.system",
            serde_json::json!({"role": "system", "content": [{"type": "text", "text": text}]}),
        )
    };
    let stream = [
        serde_json::json!({"session": session, "election": {"all_kinds": false, "keys": keys}}),
        prompt("r-old", "An older prompt."),
        prompt("r-seed", "You are Ada."),
        event(
            "r-1",
            Some("t-1"),
            "model.request",
            serde_json::json!({"rendered": "Hello."}),
        ),
        serde_json::json!({}),
    ]
    .map(|line| format!("{line}\n"))
    .concat();
    let named = EnterReplay {
        source: ReplaySource {
            session: "s-1".into(),
            run: "r-1".into(),
            through: 1,
        },
        turns: 1,
        bytes: stream.len() as u64,
        sha256: digest(stream.as_bytes()),
        go_on: None,
    };
    (stream, named)
}

pub(super) fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

/// **A replay's stream is judged before anything is recorded**
/// (`weaver-coordinator-Spec` section 6.1): each fault of the memfd or of the
/// stream refuses the enter and leaves the sink empty. A stream that judges
/// goes on, with no state member, and the open seats the prompt of the newest
/// run in it.
///
/// Perturbations: drop any one check of `judge_replay_memfd` and its case goes
/// on; seat every prompt line, and two digests stand for one.
#[test]
fn a_replays_stream_is_judged_before_anything_is_recorded() {
    type Change = fn(&mut weaver_types::replay_stream::EnterReplay, &mut String);
    let cases: [(&str, bool, Option<Change>); 9] = [
        ("good", true, None),
        ("unsealed", false, None),
        ("none handed", true, None),
        ("bytes", true, Some(|named, _| named.bytes += 1)),
        (
            "digest",
            true,
            Some(|named, _| named.sha256 = digest(b"other")),
        ),
        ("turns", true, Some(|named, _| named.turns = 2)),
        (
            "range",
            true,
            Some(|named, _| named.source.run = "a\nb".into()),
        ),
        (
            "run",
            true,
            Some(|named, _| named.source.run = "r-2".into()),
        ),
        (
            "session",
            true,
            Some(|named, stream| {
                let end = stream.find('\n').unwrap();
                let opener = stream[..end].replacen("\"session\":\"", "\"session\":\"x", 1);
                stream.replace_range(..end, &opener);
                named.bytes = stream.len() as u64;
                named.sha256 = digest(stream.as_bytes());
            }),
        ),
    ];
    for (name, sealed, change) in cases {
        let dir = crate::scratch::dir(format!(
            "weaver-replay-stream-{}-{}",
            std::process::id(),
            name.replace(' ', "-")
        ));
        let sink_path = dir.join("trace.ndjson");
        let sink = crate::scratch::mirrored_sink(&sink_path);
        let mut harness = loop_harness(&dir, None);
        let mut payload = loop_enter(weaver_types::EnterBinding::Diagnostic, None);
        let (mut stream, mut named) = stream_of_one_turn();
        if let Some(change) = change {
            change(&mut named, &mut stream);
        }
        payload.replay = Some(named);
        assert!(payload.well_formed());
        let seals = if sealed {
            every_seal()
        } else {
            nix::fcntl::SealFlag::F_SEAL_WRITE
        };
        let handed = Handed {
            replay: (name != "none handed").then(|| memfd_holding(stream.as_bytes(), seals)),
            ..Handed::default()
        };
        match (name, harness.enter_handed(payload, Some(sink), handed)) {
            // No engine stands here, so a stream that judges ends at its fork.
            ("good", Err(EnterFailure::AfterLoad(run, _))) => {
                assert!(run.state.is_none(), "no state member stands");
                assert_eq!(run.held_prompt, [digest(b"You are Ada.")]);
                let held = run.diagnostic.as_ref().and_then(|seat| seat.held.as_ref());
                assert_eq!(held.map(|held| held.events.len()), Some(3));
            }
            ("good", _) => panic!("a stream that judges goes on to the engine"),
            (_, Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed))) => {
                let held = crate::scratch::read_sink(&sink_path).expect("reads");
                assert!(held.is_empty(), "{name} recorded: {held}");
            }
            _ => panic!("{name} is refused before anything is recorded"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// **A replay's stream is the last descriptor present, and no state channel is
/// taken beside it** (`weaver-admin-coordinator-contract` section 3).
///
/// Perturbation: keep the state end under a named stream.
#[test]
fn a_replays_stream_is_the_last_descriptor_present() {
    use std::os::fd::AsRawFd as _;
    let fd = || OwnedFd::from(File::open("/dev/null").expect("a descriptor"));
    let raw = |slot: &Option<OwnedFd>| slot.as_ref().map(|fd| fd.as_raw_fd());
    let (first, second) = (fd(), fd());
    let two = second.as_raw_fd();
    let handed = take_diagnostic_descriptors(true, Some(first), Some(second), [None, None]);
    assert_eq!(raw(&handed.replay), Some(two));
    assert!(handed.state_end.is_none() && handed.entries.is_none());
    let only = fd();
    let one_alone = only.as_raw_fd();
    let handed = take_diagnostic_descriptors(true, Some(only), None, [None, None]);
    assert_eq!(raw(&handed.replay), Some(one_alone));
    let state = fd();
    let end = state.as_raw_fd();
    let handed = take_diagnostic_descriptors(false, Some(state), None, [None, None]);
    assert_eq!(
        (raw(&handed.state_end), raw(&handed.replay)),
        (Some(end), None)
    );
}

/// **The act records' memfd is the last descriptor present, and the laid
/// schema's the one before it** (`weaver-admin-coordinator-contract` section 3):
/// with no member the acts sit in the state end's slot, under a serving load
/// with a member in the entries' slot, under a state-form seed in the fourth;
/// a schema named beside them takes the slot before; an enter naming
/// neither takes none, leaving the earlier slots as they arrived.
///
/// Perturbations: take the fourth slot alone for the acts, and the serving
/// cases hand no memfd; pop the schema before the acts, and the two trade.
#[test]
fn the_acts_memfd_is_the_last_descriptor_present() {
    use std::os::fd::AsRawFd as _;
    let fd = || OwnedFd::from(File::open("/dev/null").expect("a descriptor"));
    let raw = |slot: &Option<OwnedFd>| slot.as_ref().map(|fd| fd.as_raw_fd());
    let taken = |handed: &Handed| {
        (
            raw(&handed.state_end),
            raw(&handed.entries),
            raw(&handed.schema),
            raw(&handed.acts),
        )
    };
    let (a, b, c) = (fd(), fd(), fd());
    let (ra, rb, rc) = (a.as_raw_fd(), b.as_raw_fd(), c.as_raw_fd());
    let handed = take_named_memfds(false, true, false, Some(a), None, [None, None]);
    assert_eq!(taken(&handed), (None, None, None, Some(ra)));
    let handed = take_named_memfds(false, true, false, Some(b), Some(c), [None, None]);
    assert_eq!(taken(&handed), (Some(rb), None, None, Some(rc)));
    let (d, e, f) = (fd(), fd(), fd());
    let (rd, re, rf) = (d.as_raw_fd(), e.as_raw_fd(), f.as_raw_fd());
    let handed = take_named_memfds(false, true, false, Some(d), Some(e), [Some(f), None]);
    assert_eq!(taken(&handed), (Some(rd), Some(re), None, Some(rf)));
    let (g, h) = (fd(), fd());
    let (rg, rh) = (g.as_raw_fd(), h.as_raw_fd());
    let handed = take_named_memfds(false, false, false, Some(g), Some(h), [Some(fd()), None]);
    assert_eq!(taken(&handed), (Some(rg), Some(rh), None, None));
    // A serving load: the state end, the schema, the acts.
    let (i, j, k) = (fd(), fd(), fd());
    let (ri, rj, rk) = (i.as_raw_fd(), j.as_raw_fd(), k.as_raw_fd());
    let handed = take_named_memfds(true, true, false, Some(i), Some(j), [Some(k), None]);
    assert_eq!(taken(&handed), (Some(ri), None, Some(rj), Some(rk)));
    // A state-form install: all five.
    let (l, m, n, o) = (fd(), fd(), fd(), fd());
    let (rl, rm, rn, ro) = (l.as_raw_fd(), m.as_raw_fd(), n.as_raw_fd(), o.as_raw_fd());
    let handed = take_named_memfds(true, true, false, Some(l), Some(m), [Some(n), Some(o)]);
    assert_eq!(taken(&handed), (Some(rl), Some(rm), Some(rn), Some(ro)));
    // A schema with no acts: the last descriptor is the schema's.
    let (q, r) = (fd(), fd());
    let (rq, rr) = (q.as_raw_fd(), r.as_raw_fd());
    let handed = take_named_memfds(true, false, false, Some(q), Some(r), [None, None]);
    assert_eq!(taken(&handed), (Some(rq), None, Some(rr), None));
    // A run that plays on: its streams' stand after the schema and the acts.
    let (s, t, u, v) = (fd(), fd(), fd(), fd());
    let (rs, rt, ru, rv) = (s.as_raw_fd(), t.as_raw_fd(), u.as_raw_fd(), v.as_raw_fd());
    let handed = take_named_memfds(true, true, true, Some(s), Some(t), [Some(u), Some(v)]);
    assert_eq!(taken(&handed), (Some(rs), None, Some(rt), Some(ru)));
    assert_eq!(raw(&handed.replay), Some(rv));
}

/// **A sink that does not take the records refuses after `load`, before
/// `Ready`** (`weaver-coordinator-Spec` section 6.1): the drain directly after the
/// last record is bounded, 10 seconds by the Spec and shortened here, and an
/// `Expired` refuses `DescriptorsUnusable`, with no prompt authored after it.
///
/// Perturbations, each watched to fail: skip the drain, or take `Expired` as
/// emptied, and the enter answers `Ready` with the records still queued.
#[test]
fn a_sink_that_does_not_take_the_acts_refuses_after_load() {
    assert_eq!(ACTS_DRAIN_BOUND, std::time::Duration::from_secs(10));
    let form = canonical(&two());
    let dir = crate::scratch::dir(format!("weaver-acts-stalled-{}", std::process::id()));
    let harness = Coordinator {
        coordination: crate::channel::bind_coordination(&dir.join("coordination.sock"))
            .expect("bind"),
        organs: OrganBinaries {
            loop_launch: None,
            classify: None,
            spu: "/nonexistent/weaver-spu".into(),
            gate: "/nonexistent/weaver-gate".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::BeforeEnter,
        composer: Some(weaver_trace::LoopIdentity::compiled("test")),
    };
    // A sink filled to its capacity and read by nobody, as a service that
    // stopped reading past its full buffer: the writer's first write blocks,
    // so nothing past it reaches the sink.
    let (writer, reader) = std::os::unix::net::UnixStream::pair().expect("a sink pair");
    let writer = OwnedFd::from(writer);
    nix::fcntl::fcntl(
        &writer,
        nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
    )
    .expect("nonblocking");
    while nix::unistd::write(&writer, &[0u8; 4096]).is_ok() {}
    nix::fcntl::fcntl(
        &writer,
        nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::empty()),
    )
    .expect("blocking");
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    // **The member answers `restored` empty**, which every `Seeding` enter
    // asks before `load` (`weaver-coordinator-Spec` section 6.1).
    let answering = far.try_clone().expect("clone");
    let member = std::thread::spawn(move || {
        use std::io::{BufRead as _, Write as _};
        let mut answers = answering.try_clone().expect("clone");
        for line in std::io::BufReader::new(answering).lines() {
            let Ok(line) = line else { break };
            if line.starts_with(r#"{"ask":{"restored""#)
                && writeln!(
                    answers,
                    "{}",
                    crate::replay::tests::numbered(&line, r#"{"answer":{"restored":{}}}"#)
                )
                .is_err()
            {
                break;
            }
        }
    });
    ACTS_DRAIN_BOUND_IN_TEST.with(|bound| bound.set(Some(std::time::Duration::from_millis(200))));
    let entered = harness.enter_with_setup(
        handing_payload(form.as_bytes(), 2),
        Some(writer),
        Handed {
            state_end: Some(OwnedFd::from(near)),
            acts: Some(memfd_holding(form.as_bytes(), every_seal())),
            ..Handed::default()
        },
        None,
    );
    ACTS_DRAIN_BOUND_IN_TEST.with(|bound| bound.set(None));
    // **The sink's reader goes before the answer is judged**, so the
    // writer's blocked write fails and its thread can end: a run dropped
    // while it waits on a full sink would wait for ever, and a failing
    // assertion below would hang the suite rather than fail it.
    drop(reader);
    let run = match entered {
        Err(EnterFailure::AfterLoad(run, LifecycleRefusal::DescriptorsUnusable { word: None })) => {
            run
        }
        Err(EnterFailure::AfterLoad(_, other)) => panic!("refused otherwise: {other:?}"),
        Err(EnterFailure::BeforeLoad(other)) => panic!("refused before load: {other:?}"),
        Ok(_) => panic!("the enter answered Ready over a sink that took nothing"),
    };
    assert!(
        run.held_prompt.is_empty(),
        "no prompt entered after the refusal"
    );
    let boundary = run.recorder.serving().expect("a serving record").boundary();
    assert_eq!(
        boundary.admitted,
        Some(weaver_trace::Sequence(2)),
        "load and two acts admitted"
    );
    assert_ne!(
        boundary.committed,
        Some(weaver_trace::Sequence(2)),
        "the last act never reached the sink"
    );
    drop(run);
    drop(far);
    member.join().expect("the member double ends");
    let _ = std::fs::remove_dir_all(&dir);
}
