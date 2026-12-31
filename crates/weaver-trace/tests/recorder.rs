//! conforms: trace-one-line-per-event
//! conforms: trace-load-carries-the-tee-election
//! conforms: trace-load-names-its-loop-and-its-member
//! conforms: trace-large-integers-as-decimal-strings
//! conforms: trace-admission-precedes-fan-out
//! conforms: trace-one-rendering-two-holders
//! conforms: trace-sequence-gapless
//! conforms: trace-bracket-kind-omits-payload
//! conforms: trace-envelope-flattens
//! conforms: trace-turn-close-internally-tagged
//! conforms: trace-output-carries-the-counts
//! conforms: trace-recall-records-the-ask-and-its-identities
//! conforms: trace-restored-message-is-turnless-and-whole
//! conforms: trace-score-records-the-verdict-and-its-terms
//!
//! Recorder tests of `weaver-trace-Spec` section 10. Verified removals are
//! named at the watches that hold them. Not every test names a perturbation.

use std::fs::File;
use std::io::Read;
use std::os::fd::OwnedFd;

use weaver_trace::{
    Envelope, Event, Failure, Kind, MonotonicNs, Payload, Recorder, RunRef, Sequence, SessionRef,
    StopReason, SubmitRefusal, Subsystem, TurnClose, TurnRef, raw_payload,
};

/// A path under the temp directory, removed when the test ends, pass or
/// fail: the guard drops on the unwind a failed assertion takes as on a clean
/// return, so no run leaves a sink behind (#690 item C2.9).
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        match std::fs::symlink_metadata(&self.0) {
            Ok(meta) if meta.is_dir() => drop(std::fs::remove_dir_all(&self.0)),
            Ok(_) => drop(std::fs::remove_file(&self.0)),
            Err(_) => {}
        }
    }
}

impl std::ops::Deref for Scratch {
    type Target = std::path::Path;
    fn deref(&self) -> &std::path::Path {
        &self.0
    }
}

impl AsRef<std::path::Path> for Scratch {
    fn as_ref(&self) -> &std::path::Path {
        &self.0
    }
}

fn sink() -> (OwnedFd, Scratch) {
    let path = Scratch(std::env::temp_dir().join(format!(
        "weaver-trace-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    // Made exclusively, so a path planted there, a link included, refuses
    // rather than being written through. A leftover from an earlier run that
    // panicked under the same pid is removed first, and removing a link
    // removes the link and not its target.
    let _ = std::fs::remove_file(&path.0);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path.0)
        .expect("temp sink");
    (OwnedFd::from(file), path)
}

fn recorder() -> (Recorder, Scratch) {
    let (fd, path) = sink();
    let r = Recorder::receive(
        fd,
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    (r, path)
}

fn envelope(kind: Kind, turn: Option<&str>) -> Envelope {
    Envelope {
        session: SessionRef("s-1".into()),
        run: RunRef("r-1".into()),
        turn: turn.map(|t| TurnRef(t.into())),
        sequence: Sequence(0),
        kind,
        subsystem: Subsystem::Coordinator,
        causal_parent: None,
        wall_ms: 1_754_400_000_000,
        monotonic_ns: MonotonicNs(9_007_199_254_740_993),
    }
}

fn event(kind: Kind, turn: Option<&str>, payload: Option<Payload>) -> Event {
    Event {
        envelope: envelope(kind, turn),
        payload,
    }
}

/// The elections a load declares. Every `load` event carries them as of
/// 2026-08-21, so a record says what posture it was written in.
/// `turn.started`'s payload, the request the turn was handed, per
/// `weaver-trace-Spec` section 3 as of 2026-12-02.
fn started() -> Option<Payload> {
    Some(Payload::TurnStarted(weaver_trace::TurnStarted {
        request: "the request".into(),
        source: None,
        loop_name: None,
        conversation: None,
        person: None,
        exchange: None,
    }))
}

fn elections() -> Payload {
    Payload::Elections(Box::new(weaver_trace::Elections {
        beside: None,
        loops: Vec::new(),
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: Some(weaver_trace::Election::default()),
        state_member: false,
        declaration: Default::default(),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::compiled("test"),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con: None,
        changes: None,
        files: None,
    }))
}

fn user_message(turn: &str) -> Event {
    event(
        Kind::MessageUser,
        Some(turn),
        Some(Payload::Message(
            raw_payload("{\"role\":\"user\",\"content\":[]}").unwrap(),
        )),
    )
}

/// One line per event: a payload carrying an embedded newline renders to one
/// line, serde escaping it to `\n`.
///
/// Perturbation: bypass the escaping by splicing octets that carry a raw
/// newline - `raw_payload` refuses the construction, which is the mechanism,
/// and hand-building the line instead was watched to split the stream.
#[test]
fn one_line_per_event() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let prose = "line one\nline two";
    let rendered =
        serde_json::to_string(&serde_json::json!({"role":"user","text":prose})).expect("renders");
    r.submit(event(
        Kind::MessageUser,
        Some("t-1"),
        Some(Payload::Message(raw_payload(&rendered).unwrap())),
    ))
    .unwrap();
    r.drain().unwrap();
    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert_eq!(
        out.lines().count(),
        2,
        "two events, two lines, embedded newline escaped"
    );
}

/// A raw newline in submitted octets cannot enter, in either position: JSON
/// forbids one inside a string, and the separator check refuses one between
/// tokens, where pretty-printing legally puts it.
#[test]
fn raw_newline_octets_refuse_construction() {
    assert!(raw_payload("{\"text\":\"a\nb\"}").is_none());
    assert!(raw_payload("{\n  \"role\": \"user\"\n}").is_none());
    assert!(raw_payload("{\r\n\"role\":\"user\"}").is_none());
    assert!(
        raw_payload("{\"text\":\"a\\nb\"}").is_some(),
        "an escaped newline is two octets"
    );
}

/// The monotonic reading beyond the double-safe range serializes as a decimal
/// string and survives exactly.
///
/// Perturbation: render the reading as a bare number and a consumer parsing
/// doubles reads 9007199254740992 - one off, silently. Watched by asserting
/// on the string form, which the bare rendering fails.
#[test]
fn large_integers_render_as_decimal_strings() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.drain().unwrap();
    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert!(
        out.contains("\"monotonic_ns\":\"9007199254740993\""),
        "the reading is a decimal string: {out}"
    );
    assert!(
        out.contains("\"sequence\":\"0\""),
        "the sequence is a decimal string: {out}"
    );
    assert!(
        out.contains("\"wall_ms\":1754400000000"),
        "the wall clock stays bare: {out}"
    );
}

/// Admission precedes the fan-out: a refused submission leaves no record in
/// the structure and no line on the stream.
///
/// Perturbation: move the refusal after the append and a row appears for the
/// refused event. Watched under exactly that reordering.
#[test]
fn refused_submission_touches_neither_sink() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let err = r
        .submit(event(Kind::MessageUser, Some("t-1"), None))
        .unwrap_err();
    assert!(matches!(
        err,
        Failure::RefusedOnSubmit {
            reason: SubmitRefusal::RequiredFieldAbsent { .. }
        }
    ));
    assert_eq!(r.structure().len(), 1, "the refused event landed nowhere");
    r.drain().unwrap();
    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert_eq!(
        out.lines().count(),
        1,
        "the stream holds only the admitted event"
    );
}

/// One rendering, two holders: the bytes in the structure are the bytes on
/// the stream.
///
/// Perturbation: re-render for the writer from the event and the comparison
/// fails the moment the two paths diverge. Watched by comparing structure
/// lines against the drained file byte for byte.
#[test]
fn structure_bytes_are_stream_bytes() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(user_message("t-1")).unwrap();
    r.submit(event(
        Kind::TurnClosed,
        Some("t-1"),
        Some(Payload::TurnClosed(
            TurnClose::Stopped {
                reason: StopReason::Directive,
                cause: Some(weaver_trace::Cause { uid: 1000 }),
            }
            .into(),
        )),
    ))
    .unwrap();
    r.drain().unwrap();
    let held: String = r.structure().iter().map(|rec| rec.line.as_ref()).collect();
    let mut streamed = String::new();
    File::open(&path)
        .unwrap()
        .read_to_string(&mut streamed)
        .unwrap();
    assert_eq!(held, streamed, "one rendering reaches both holders");
}

/// The sequence is gapless over admitted events: a refused submission
/// consumes no sequence.
///
/// Perturbation: assign the sequence before admission and a refusal leaves a
/// gap. Watched under exactly that reordering.
#[test]
fn sequence_is_gapless_over_admitted_events() {
    let (mut r, _path) = recorder();
    let a = r
        .submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let _ = r
        .submit(event(Kind::MessageUser, Some("t"), None))
        .unwrap_err();
    let b = r
        .submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let c = r.submit(user_message("t-1")).unwrap();
    assert_eq!(
        (a, b, c),
        (Sequence(0), Sequence(1), Sequence(2)),
        "no gap for the refusal"
    );
}

/// **`turn.started` carries its request**, per `weaver-trace-Spec` section 3
/// as of 2026-12-02: another kind's payload and no payload at all each refuse
/// before anything is sequenced or fanned out, and the admitted line carries
/// `request`.
///
/// Perturbation: put `Kind::TurnStarted` back beside `Kind::SessionClosed`
/// in `payload_pairing_licensed`'s payload-free row and drop its own row, and
/// the bare submission is admitted while the carried one refuses.
#[test]
fn turn_started_payload_refuses_before_fan_out_and_sequence_allocation() {
    let (mut r, path) = recorder();
    let payload = Payload::Fault(raw_payload(r#"{"detail":"a licensed fault payload"}"#).unwrap());
    let refused = r.submit(event(Kind::TurnStarted, Some("t-1"), Some(payload)));
    assert!(matches!(
        refused,
        Err(Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        })
    ));
    let bare = r.submit(event(Kind::TurnStarted, Some("t-1"), None));
    assert!(
        matches!(
            &bare,
            Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::RequiredFieldAbsent { field }
            }) if field.0 == "payload"
        ),
        "a bare turn.started names its missing payload: {bare:?}"
    );
    assert_eq!(r.structure().len(), 0);
    r.drain().unwrap();
    assert!(std::fs::read(&path).unwrap().is_empty());

    assert_eq!(
        r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
            .unwrap(),
        Sequence(0)
    );
    assert_eq!(r.structure().len(), 1);
    r.drain().unwrap();
    let bytes = std::fs::read_to_string(&path).unwrap();
    assert_eq!(bytes.lines().count(), 1);
    let written: serde_json::Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(written["kind"], "turn.started");
    assert_eq!(written["sequence"], "0");
    assert_eq!(
        written["payload"],
        serde_json::json!({"request": "the request"})
    );
}

/// A payload-free kind emits no payload member at all, and the envelope
/// flattens: the line is one flat object keyed on kind at the top level.
///
/// **Read on `session.closed` as of 2026-12-02**, `turn.started` having left
/// the payload-free set when it began carrying its request, as `unload` left
/// it on 2026-10-03 and `load` on 2026-08-21. The property under test is the
/// rendering's and not that kind's, so it moves to the kind that still holds
/// it.
///
/// Perturbations: remove Event.payload's skip_serializing_if and the payload
/// absence assertion fails. Separately remove Event.envelope's serde(flatten)
/// and the no-envelope-member assertion fails. Both removals were verified.
#[test]
fn bracket_kind_omits_payload_and_line_is_flat() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::SessionClosed, None, None)).unwrap();
    let line = r
        .structure()
        .by_kind(Kind::SessionClosed)
        .next()
        .unwrap()
        .line
        .clone();
    assert!(
        !line.contains("\"payload\""),
        "no payload member on a bracket kind: {line}"
    );
    assert!(
        !line.contains("\"envelope\""),
        "the envelope flattens: {line}"
    );
    assert!(
        line.starts_with("{\"session\":"),
        "declaration order from the top: {line}"
    );
    assert!(
        line.contains("\"kind\":\"session.closed\""),
        "the dotted-name scheme's kind member: {line}"
    );
}

/// The turn close is internally tagged: one shape for both closes. **A clean
/// close always carries `reply`** (`weaver-trace-Spec` section 3, 2026-12-02):
/// `null` where the dialer received none, a decode's index, or the loop's own
/// text by digest, and the text beside it where the close carries one.
///
/// Perturbation: remove tag = "close" from TurnClose while keeping rename_all.
/// The clean close becomes an object keyed by the variant and the expected
/// payload assertion fails. Separately, skip `reply` when it is `None` and the
/// `null` assertion fails; keep `reply_text` when it is `None` and the closes
/// that name none fail.
#[test]
fn turn_close_is_internally_tagged() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let replies = [
        (
            None,
            None,
            "{\"close\":\"clean\",\"reply\":null}".to_string(),
        ),
        (
            Some(weaver_trace::Reply::Decode(2)),
            None,
            "{\"close\":\"clean\",\"reply\":{\"decode\":2}}".to_string(),
        ),
        (
            Some(weaver_trace::Reply::TextSha256("ab".repeat(32))),
            None,
            format!(
                "{{\"close\":\"clean\",\"reply\":{{\"text_sha256\":\"{}\"}}}}",
                "ab".repeat(32)
            ),
        ),
        (
            Some(weaver_trace::Reply::TextSha256("ab".repeat(32))),
            Some("Nothing was found."),
            format!(
                "{{\"close\":\"clean\",\"reply\":{{\"text_sha256\":\"{}\"}},\"reply_text\":\"Nothing was found.\"}}",
                "ab".repeat(32)
            ),
        ),
    ];
    for (reply, text, _) in &replies {
        r.submit(event(
            Kind::TurnClosed,
            Some("t-1"),
            Some(Payload::TurnClosed(
                TurnClose::Clean {
                    reply: reply.clone(),
                    reply_text: text.map(str::to_string),
                }
                .into(),
            )),
        ))
        .unwrap();
    }
    let lines: Vec<String> = r
        .structure()
        .by_kind(Kind::TurnClosed)
        .map(|record| record.line.to_string())
        .collect();
    assert_eq!(lines.len(), replies.len());
    for (line, (_, _, payload)) in lines.iter().zip(replies.iter()) {
        assert!(
            line.contains(&format!("\"payload\":{payload}")),
            "internally tagged, the reply always present: {line}"
        );
    }
}

/// A kind-to-payload mismatch refuses as malformed rather than rendering.
#[test]
fn mismatched_payload_refuses() {
    let (mut r, _path) = recorder();
    let err = r
        .submit(event(
            Kind::Load,
            None,
            Some(Payload::TurnClosed(
                TurnClose::Clean {
                    reply: None,
                    reply_text: None,
                }
                .into(),
            )),
        ))
        .unwrap_err();
    assert!(matches!(
        err,
        Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        }
    ));
}

/// **A measurement is a licensed kind-payload pair and splices verbatim**,
/// per Spec section 3: `model.measurement` takes `Payload::ModelMeasurement`
/// and no other kind takes that payload, and the SPU's rendered blob reaches
/// the line as the octets it arrived in, no re-encoding of this crate's
/// between them.
///
/// Perturbation: drop the `(ModelMeasurement, Some(ModelMeasurement))` arm of
/// `pairing_licensed` and the third submit refuses; widen it to
/// `(_, Some(ModelMeasurement))` and the fourth is admitted; round-trip
/// `render`'s body through `serde_json::Value` and the blob returns with its
/// members reordered. Watched under each, one at a time.
///
/// **This is the watch the retired test carried without naming.** Its
/// predecessor `absent_measurement_members_emit_nothing` asserted a skip
/// election this crate does not make, so its three assertions could not fail,
/// and the `submit` above them licensing this pair was the only construction
/// of it in the crate.
#[test]
fn the_measurement_is_a_licensed_pair_and_splices_verbatim() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let blob = r#"{"model":"qwen3-4b-instruct","weights_hash":"sha256:abc","input_tokens":[1,2],"output_tokens":[3],"blocks":[{"label":"turn-delta","start":0,"end":2}],"timings":{"prefill_ns":"1000","decode_ns":"2000"}}"#;
    r.submit(event(
        Kind::ModelMeasurement,
        Some("t-1"),
        Some(Payload::ModelMeasurement(
            raw_payload(blob).expect("the measurement blob splices"),
        )),
    ))
    .expect("the measurement kind takes the measurement payload");
    let line = r
        .structure()
        .by_kind(Kind::ModelMeasurement)
        .next()
        .expect("the admitted event reached the structure")
        .line
        .clone();
    assert!(
        line.contains(blob),
        "the organ's octets reach the line unaltered: {line}"
    );
    let err = r
        .submit(event(
            Kind::ModelRequest,
            Some("t-1"),
            Some(Payload::ModelMeasurement(
                raw_payload(blob).expect("the measurement blob splices"),
            )),
        ))
        .unwrap_err();
    assert!(
        matches!(
            err,
            Failure::RefusedOnSubmit {
                reason: SubmitRefusal::PayloadMalformed
            }
        ),
        "no other kind takes the measurement payload"
    );
}

/// **The output carries the session's position**, per `weaver-trace-Spec`
/// section 3: an analysis placing a turn inside the context has the record
/// and nothing else once the run is over, and a member that serializes is
/// lost silently - the line still renders and every consumer still parses.
///
/// Perturbation: drop either count from `ModelOutput` and this fails.
#[test]
fn the_output_carries_the_counts() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.submit(event(
        Kind::ModelOutput,
        Some("t-1"),
        Some(Payload::ModelOutput(weaver_trace::ModelOutput {
            invalid_utf8: Vec::new(),
            emission: "the answer".into(),
            finish: weaver_trace::Finish::Completed,
            resident: 26_214,
            capacity: 32_768,
        })),
    ))
    .unwrap();
    let line = r
        .structure()
        .by_kind(Kind::ModelOutput)
        .next()
        .unwrap()
        .line
        .clone();
    let rendered: serde_json::Value = serde_json::from_str(&line).expect("the line is one value");
    let payload = rendered
        .get("payload")
        .expect("the output carries a payload");
    assert_eq!(
        payload.get("resident").and_then(|v| v.as_u64()),
        Some(26_214),
        "the resident count reaches the record: {line}"
    );
    assert_eq!(
        payload.get("capacity").and_then(|v| v.as_u64()),
        Some(32_768),
        "the capacity reaches the record: {line}"
    );
    assert!(
        payload.get("invalid_utf8").is_none(),
        "a UTF-8 emission carries no mark, so earlier lines read unchanged: {line}"
    );
}

/// **The output carries the emission's mark**, per `weaver-trace-Spec`
/// section 3 and `weaver-spu-Spec` section 6 (#493): an emission that was
/// not UTF-8 is kept as the replaced decode, and the record says where each
/// replacement stands and which bytes it replaced.
///
/// Perturbation: drop `invalid_utf8` from `ModelOutput`, or skip it
/// unconditionally, and this fails.
#[test]
fn the_output_carries_the_emission_mark() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.submit(event(
        Kind::ModelOutput,
        Some("t-1"),
        Some(Payload::ModelOutput(weaver_trace::ModelOutput {
            invalid_utf8: vec![weaver_trace::InvalidUtf8 {
                at: 9,
                bytes: "e2".into(),
            }],
            emission: "Perfect! \u{fffd}".into(),
            finish: weaver_trace::Finish::Completed,
            resident: 26_214,
            capacity: 32_768,
        })),
    ))
    .unwrap();
    let line = r
        .structure()
        .by_kind(Kind::ModelOutput)
        .next()
        .unwrap()
        .line
        .clone();
    let rendered: serde_json::Value = serde_json::from_str(&line).expect("the line is one value");
    assert_eq!(
        rendered["payload"]["invalid_utf8"],
        serde_json::json!([{"at": 9, "bytes": "e2"}]),
        "the mark reaches the record: {line}"
    );
}

/// The boundary derives its states: committed meets admitted after a drain,
/// and queued returns to zero.
#[test]
fn boundary_derives_after_drain() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.drain().unwrap();
    let b = r.boundary();
    assert_eq!(b.admitted, Some(Sequence(1)));
    assert_eq!(b.committed, Some(Sequence(1)));
    assert_eq!(b.queued, 0);
    assert_eq!(b.last_error, None);
}

/// **Whole events cross the intake's socket** (`weaver-trace-Spec` section
/// 6): over a connected stream socket standing in for the service, each
/// record arrives as one whole line, its terminator included, in sequence,
/// and the writer reads nothing back.
#[test]
fn whole_events_cross_a_socket_sink() {
    use std::io::BufRead as _;
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("a sink pair");
    let mut r = Recorder::receive(
        OwnedFd::from(near),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.drain().unwrap();
    assert_eq!(r.boundary().committed, Some(Sequence(1)));
    drop(r);
    let lines: Vec<String> = std::io::BufReader::new(far)
        .lines()
        .map(|line| line.expect("a whole line"))
        .collect();
    let kinds: Vec<String> = lines
        .iter()
        .map(|line| {
            let value: serde_json::Value = serde_json::from_str(line).expect("one value");
            value["kind"].as_str().unwrap_or_default().to_string()
        })
        .collect();
    assert_eq!(kinds, ["load", "turn.started"]);
}

/// **A service that stops ends the run's sink, and the next write fails so**
/// (`weaver-trace-Spec` section 6): with the far end closed, the write is
/// named on the boundary and the drain returns the failure, the process
/// standing rather than ended by `SIGPIPE`.
#[test]
fn a_closed_intake_fails_the_next_write() {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("a sink pair");
    drop(far);
    let mut r = Recorder::receive(
        OwnedFd::from(near),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    assert!(r.drain().is_err(), "the drain names the failed write");
    let b = r.boundary();
    assert_eq!(b.committed, None, "nothing reached the sink");
    assert!(b.last_error.is_some(), "the write's failure is named");
}

/// An event bound to another session refuses: the recorder records one run.
#[test]
fn foreign_session_refuses() {
    let (mut r, _path) = recorder();
    let mut e = event(Kind::Load, None, Some(elections()));
    e.envelope.session = SessionRef("s-2".into());
    let err = r.submit(e).unwrap_err();
    assert!(matches!(err, Failure::RefusedOnSubmit { .. }));
}

/// A pretty-printed payload that bypasses `raw_payload` still refuses at
/// render: the two layers hold the same line, construction first and the
/// render choke point as the backstop for a `RawValue` built any other way.
///
/// Perturbation: remove the interior-newline check from `render` and the
/// stream gains extra lines from one event. Watched under exactly that
/// removal.
#[test]
fn pretty_printed_payload_refuses_at_render() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let pretty = "{\n  \"role\": \"user\",\n  \"content\": []\n}";
    let bypassed = serde_json::value::RawValue::from_string(pretty.to_string())
        .expect("valid JSON, construction alone admits it");
    let err = r
        .submit(event(
            Kind::MessageUser,
            Some("t-1"),
            Some(Payload::Message(bypassed)),
        ))
        .unwrap_err();
    assert!(matches!(
        err,
        Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        }
    ));
    assert_eq!(r.structure().len(), 1, "the refused event landed nowhere");
}

/// **`unload` always carries `UnloadClose`**, per Spec section 3 as of
/// 2026-10-03: its cause, and the grant surface only where a member stood,
/// and the close's shape on any other kind refuses. Perturbation: put
/// `Unload` back in the payload-free arm of the pairing and the bare unload
/// passes; widen the close's arm to `(_, Some(Unload))` and the session close
/// carrying it passes.
#[test]
fn the_unload_always_carries_its_close() {
    let (mut r, _path) = recorder();
    let close = || {
        Some(Payload::Unload(weaver_trace::UnloadClose {
            grant_surface: Some(weaver_trace::GrantSurface::Varied),
            cause: Some(weaver_trace::Cause { uid: 1000 }),
            forced: false,
            forced_by: None,
            release: None,
        }))
    };
    let bare = r.submit(event(Kind::Unload, None, None)).unwrap_err();
    assert!(matches!(
        bare,
        Failure::RefusedOnSubmit {
            reason: SubmitRefusal::RequiredFieldAbsent { .. }
        }
    ));
    r.submit(event(Kind::Unload, None, close()))
        .expect("the close on every unload");
    let err = r
        .submit(event(Kind::SessionClosed, None, close()))
        .unwrap_err();
    assert!(matches!(
        err,
        Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        }
    ));
    let rendered = serde_json::to_value(weaver_trace::UnloadClose {
        grant_surface: Some(weaver_trace::GrantSurface::Unreadable),
        cause: Some(weaver_trace::Cause { uid: 1000 }),
        forced: false,
        forced_by: None,
        release: None,
    })
    .expect("renders");
    assert_eq!(
        rendered,
        serde_json::json!({"grant_surface": "unreadable", "cause": {"uid": 1000}, "forced": false})
    );
    // No member stood and the worker unwound itself: both absent, never null;
    // `forced` is a fact and always written (A3.2).
    let bare = serde_json::to_value(weaver_trace::UnloadClose {
        grant_surface: None,
        cause: None,
        forced: false,
        forced_by: None,
        release: None,
    })
    .expect("renders");
    assert_eq!(bare, serde_json::json!({"forced": false}));
}

/// A run-level kind carrying a turn refuses: a join key the work never held
/// would be a false attribution. `fault` stays exempt, its option being the
/// caller's fact.
#[test]
fn turn_on_run_level_kind_refuses() {
    let (mut r, _path) = recorder();
    for kind in [Kind::Load, Kind::Unload, Kind::SessionClosed] {
        let err = r.submit(event(kind, Some("t-1"), None)).unwrap_err();
        assert!(
            matches!(
                err,
                Failure::RefusedOnSubmit {
                    reason: SubmitRefusal::PayloadMalformed
                }
            ),
            "{kind:?} with a turn must refuse"
        );
    }
    assert_eq!(r.structure().len(), 0);
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let fault = raw_payload("{\"kind\":\"stub\"}").unwrap();
    r.submit(event(Kind::Fault, Some("t-1"), Some(Payload::Fault(fault))))
        .unwrap();
    let fault2 = raw_payload("{\"kind\":\"stub\"}").unwrap();
    r.submit(event(Kind::Fault, None, Some(Payload::Fault(fault2))))
        .unwrap();
}

/// A failed write is terminal and named: committed never advances past the
/// first failed sequence, later queued records are discarded with the
/// accounting kept consistent, and drain returns `CommitFailed` identifying
/// the record.
#[test]
#[cfg(target_os = "linux")]
fn failed_write_is_terminal_and_named() {
    let file = File::create("/dev/full").expect("dev full");
    let mut r = Recorder::receive(
        OwnedFd::from(file),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let err = r.drain().unwrap_err();
    match err {
        Failure::CommitFailed { sequence, .. } => assert_eq!(sequence, Sequence(0)),
        other => panic!("drain names the failed record, got {other:?}"),
    }
    let b = r.boundary();
    assert_eq!(
        b.committed, None,
        "committed never advances past the failure"
    );
    assert_eq!(b.queued, 0, "accounting stays consistent");
    let next = r
        .submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap_err();
    assert!(matches!(
        next,
        Failure::CommitFailed {
            sequence: Sequence(0),
            ..
        }
    ));
}

/// Pressure is a reading on a recorded event and never a failure of one, per
/// `weaver-trace-Spec` section 9 as of 2026-08-22. The test drives a real
/// pipe past the mark, confirms every submission landed in the structure,
/// reads the depth from the recorder at the crossing, then kills the sink and
/// confirms the terminal-failure discard keeps the accounting consistent. The
/// absolute-full case blocks by design and is not driven here, the block
/// being backpressure a test cannot observe ending.
///
/// **This test asserted the property before the shape carried it.** It read
/// the depth off `Err(Failure::CommitPressure)` while asserting in the same
/// breath that "the report is not a refusal", which is the contradiction the
/// shape now resolves: a submission that landed answers `Ok`.
#[test]
fn high_water_reports_on_recorded_events() {
    use weaver_trace::HIGH_WATER_MARK;
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let mut r = Recorder::receive(
        OwnedFd::from(pipe_writer),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let mut submitted = 1usize;
    let mut reported = 0usize;
    let mut depth_at_first_report = None;
    while reported == 0 && submitted < 4 * HIGH_WATER_MARK {
        match r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload("{\"kind\":\"stub\"}").unwrap())),
        )) {
            Ok(_) => submitted += 1,
            Err(other) => panic!("a submission that lands answers Ok: {other:?}"),
        }
        // The reading is taken after the submission, which is where the
        // harness takes it: the depth is the recorder's own and not the
        // submission's answer.
        let pressure = r.pressure();
        if pressure.over_mark {
            reported += 1;
            depth_at_first_report = Some(pressure.queued);
        }
    }
    assert!(reported > 0, "the mark was crossed and reported");
    assert!(
        depth_at_first_report.unwrap() > HIGH_WATER_MARK,
        "the report carries the depth that crossed the mark"
    );
    assert_eq!(
        r.structure().len(),
        submitted,
        "every reported submission landed: the report is not a refusal"
    );
    drop(reader);
    let _ = r.drain();
    assert_eq!(
        r.boundary().queued,
        0,
        "discard keeps the accounting consistent"
    );
}

/// **The pressure reading keeps the run's peak depth** (#120;
/// `weaver-trace-Spec` section 6): a sink that takes nothing lets records
/// queue, and once it reads again and the queue empties, the reading's peak is
/// still the highest depth reached, never lowered by the drain. Perturbations:
/// never raise the peak, and it reads zero; carry the current depth as the
/// peak, and the drained queue reads zero.
#[test]
fn the_pressure_reading_keeps_the_runs_peak_depth() {
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let mut r = Recorder::receive(
        OwnedFd::from(pipe_writer),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    assert_eq!(r.pressure().peak, 1, "one record has been queued");
    let account = format!("{{\"kind\":\"{}\"}}", "x".repeat(8_192));
    let mut seen = 0;
    for _ in 0..32 {
        r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload(&account).unwrap())),
        ))
        .unwrap();
        seen = seen.max(r.pressure().queued);
    }
    assert!(seen > 0, "records queued behind the stopped sink");
    let drainer = std::thread::spawn(move || {
        let mut reader = reader;
        let mut sink = Vec::new();
        let _ = reader.read_to_end(&mut sink);
    });
    r.drain().expect("the sink reads again");
    let pressure = r.pressure();
    assert_eq!(pressure.queued, 0, "the queue emptied");
    assert!(
        pressure.peak >= seen && pressure.peak <= 33,
        "the peak is the highest depth reached: {} against {seen} seen",
        pressure.peak
    );
    drop(r);
    drainer.join().expect("the reader");
}

/// **A drain bounded by a deadline returns at it, naming what it forfeits**
/// (`weaver-trace-Spec` section 7): a sink that takes nothing leaves records
/// queued, and `drain_by` answers `Expired` with their count at the deadline
/// rather than waiting on them; once the sink takes them again it answers
/// `Emptied`. Perturbation: wait without the deadline, and the call never
/// returns.
#[test]
fn a_drain_by_a_deadline_returns_at_it_naming_the_queued() {
    use weaver_trace::Drained;
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let mut r = Recorder::receive(
        OwnedFd::from(pipe_writer),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    // Enough to fill the pipe and leave records queued behind the writer.
    let account = format!("{{\"kind\":\"{}\"}}", "x".repeat(8_192));
    for _ in 0..32 {
        r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload(&account).unwrap())),
        ))
        .unwrap();
    }
    let started = std::time::Instant::now();
    let deadline = started + std::time::Duration::from_millis(200);
    match r.drain_by(deadline).expect("no failure") {
        Drained::Expired { queued } => assert!(queued > 0, "{queued}"),
        Drained::Emptied => panic!("the pipe took 256 KiB unread"),
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    let drainer = std::thread::spawn(move || {
        let mut reader = reader;
        let mut sink = Vec::new();
        let _ = reader.read_to_end(&mut sink);
    });
    let far = std::time::Instant::now() + std::time::Duration::from_secs(10);
    assert_eq!(r.drain_by(far).expect("no failure"), Drained::Emptied);
    drop(r);
    drainer.join().expect("the reader");
}

/// **An abandoned recorder is dropped without waiting on its stuck writer**
/// (#117; Codex on #119, round 1): after `drain_by` answers `Expired` and the
/// caller abandons the writer, its queued records forfeited
/// (`weaver-trace-PRD` section 4.2), dropping the recorder returns with the
/// sink still open and unread, and the worker can exit. Perturbation: join
/// the writer on drop as before, and the drop never returns.
#[test]
fn a_recorder_whose_drain_expired_drops_without_waiting_on_its_writer() {
    use weaver_trace::Drained;
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let mut r = Recorder::receive(
        OwnedFd::from(pipe_writer),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let account = format!("{{\"kind\":\"{}\"}}", "x".repeat(8_192));
    for _ in 0..32 {
        r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload(&account).unwrap())),
        ))
        .unwrap();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
    assert!(matches!(
        r.drain_by(deadline).expect("no failure"),
        Drained::Expired { .. }
    ));
    r.abandon();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(r);
        let _ = tx.send(());
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok(),
        "the drop returns with the sink still stuck"
    );
    drop(reader);
}

/// A fault padded to about a kibibyte, the record that fills the queue.
fn padded_fault() -> Event {
    let account = format!("{{\"pad\":\"{}\"}}", "x".repeat(1_024));
    event(
        Kind::Fault,
        None,
        Some(Payload::Fault(raw_payload(&account).unwrap())),
    )
}

/// A recorder whose sink has stalled with its queue held at
/// `QUEUE_DEPTH - UNLOAD_RESERVE`, and its unread reader. The run's `load`
/// is written first. Its next record is larger than the pipe can hold, so
/// the writer can never finish it while the reader is unread, which a short
/// drain confirms. A record keeps its slot until its write finishes, so no
/// slot frees while the queue fills, however the threads are scheduled. The
/// fill runs on its own thread and is bounded, so a reserve that blocks too
/// early fails here rather than hanging the test.
fn stalled_at_the_reserve() -> (Recorder, std::io::PipeReader) {
    use weaver_trace::{Drained, QUEUE_DEPTH, UNLOAD_RESERVE};
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut r = Recorder::receive(
            OwnedFd::from(pipe_writer),
            RunRef("r-1".into()),
            SessionRef("s-1".into()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("receives");
        r.submit(event(Kind::Load, None, Some(elections())))
            .unwrap();
        let now = std::time::Instant::now;
        assert!(
            matches!(
                r.drain_by(now() + std::time::Duration::from_secs(5)),
                Ok(Drained::Emptied)
            ),
            "the load is written before the sink stalls"
        );
        let stall = format!("{{\"pad\":\"{}\"}}", "x".repeat(2 << 20));
        r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload(&stall).unwrap())),
        ))
        .unwrap();
        assert!(
            matches!(
                r.drain_by(now() + std::time::Duration::from_millis(100)),
                Ok(Drained::Expired { .. })
            ),
            "the stalling record does not fit the sink"
        );
        for _ in 0..QUEUE_DEPTH {
            if r.pressure().queued >= QUEUE_DEPTH - UNLOAD_RESERVE {
                break;
            }
            r.submit(padded_fault()).unwrap();
        }
        assert_eq!(
            r.pressure().queued,
            QUEUE_DEPTH - UNLOAD_RESERVE,
            "the queue fills to the reserve"
        );
        let _ = tx.send(r);
    });
    let r = rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the queue fills to the reserve within its bound");
    (r, reader)
}

/// **The queue's last slot is the run's `unload`'s** (`weaver-trace-Spec`
/// section 7, the reserve): every other record blocks once the queue holds
/// `QUEUE_DEPTH - UNLOAD_RESERVE`, so a stalled sink can never leave the
/// terminal event without room, and `unload` is admitted at once there.
/// Each case ends by failing the sink, which admits the waiting fault, and
/// `submit` answers `Ok` for it. A fault whose `submit` began after the sink
/// failed would be refused with that failure. So before it fails the sink,
/// each case waits until the fault's submitter has read as asleep in its
/// `/proc` stat on every sample through the whole hold. A sleep on a short
/// lock before the reserve does not last the hold, so the fault is waiting at
/// the reserve when the sink fails.
/// Perturbations: admit every kind to the full depth, and the first case's
/// fault takes the last slot. Hold the unload to the reserve as well, and
/// the second case's unload is never admitted. Make the stalling record a
/// small one and hold the writer off until the queue is full, as a loaded
/// box can, and the writer frees a slot for the first case's fault. Make
/// `submit` answer the sink's standing failure after it queues its record,
/// and each case fails on its own.
#[test]
#[cfg(target_os = "linux")]
fn the_queues_last_slot_is_reserved_for_unload() {
    let wait = std::time::Duration::from_secs(5);
    let held = std::time::Duration::from_millis(300);
    let outcome = |answer: Result<weaver_trace::Sequence, weaver_trace::Failure>| match answer {
        Ok(_) => "a fault admitted".to_string(),
        Err(failure) => format!("a fault refused: {failure:?}"),
    };

    // At the reserve, a record other than unload waits for room.
    let (mut r, reader) = stalled_at_the_reserve();
    let (tx, rx) = std::sync::mpsc::channel();
    let (task_tx, task_rx) = std::sync::mpsc::channel();
    let submitter = std::thread::spawn(move || {
        task_tx.send(this_thread_in_proc()).unwrap();
        tx.send(outcome(r.submit(padded_fault()))).unwrap();
    });
    let task = submitter_task(&task_rx, wait);
    waits_at_the_reserve(&task, &rx, held, wait);
    drop(reader);
    assert_eq!(
        rx.recv_timeout(wait).as_deref(),
        Ok("a fault admitted"),
        "the failed sink admits the waiting fault"
    );
    submitter.join().expect("the submitter ends");

    // The unload is admitted into its reserved slot at once, and any other
    // record still waits on the stalled sink.
    let (mut r, reader) = stalled_at_the_reserve();
    let (tx, rx) = std::sync::mpsc::channel();
    let (task_tx, task_rx) = std::sync::mpsc::channel();
    let submitter = std::thread::spawn(move || {
        task_tx.send(this_thread_in_proc()).unwrap();
        r.submit(event(
            Kind::Unload,
            None,
            Some(Payload::Unload(weaver_trace::UnloadClose {
                grant_surface: None,
                cause: None,
                forced: false,
                forced_by: None,
                release: None,
            })),
        ))
        .unwrap();
        tx.send("unload admitted".to_string()).unwrap();
        tx.send(outcome(r.submit(padded_fault()))).unwrap();
    });
    let task = submitter_task(&task_rx, wait);
    assert_eq!(rx.recv_timeout(wait).as_deref(), Ok("unload admitted"));
    waits_at_the_reserve(&task, &rx, held, wait);
    drop(reader);
    assert_eq!(
        rx.recv_timeout(wait).as_deref(),
        Ok("a fault admitted"),
        "the failed sink admits the waiting fault"
    );
    submitter.join().expect("the submitter ends");
}

/// The calling thread's directory under `/proc`, where another thread of
/// the process reads whether it sleeps, or why it cannot be named.
#[cfg(target_os = "linux")]
fn this_thread_in_proc() -> Result<std::path::PathBuf, String> {
    std::fs::read_link("/proc/thread-self")
        .map(|task| std::path::Path::new("/proc").join(task))
        .map_err(|error| format!("/proc/thread-self: {error}"))
}

/// The submitter's `/proc` directory, as its thread sent it.
#[cfg(target_os = "linux")]
fn submitter_task(
    task_rx: &std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>,
    wait: std::time::Duration,
) -> std::path::PathBuf {
    match task_rx.recv_timeout(wait) {
        Ok(Ok(task)) => task,
        Ok(Err(error)) => panic!("the submitter cannot be watched: {error}"),
        Err(error) => panic!("the submitter did not start: {error}"),
    }
}

/// Returns once the thread at `task` has read as asleep (`S` in its `/proc`
/// stat) on every 10 ms sample through `held`, with no answer on `rx`, as a
/// submitter waiting at the reserve does. Any other state starts the hold
/// again. An answer means the submission did not wait, and fails the test,
/// as does `bound`, which names the last state read.
#[cfg(target_os = "linux")]
fn waits_at_the_reserve(
    task: &std::path::Path,
    rx: &std::sync::mpsc::Receiver<String>,
    held: std::time::Duration,
    bound: std::time::Duration,
) {
    let deadline = std::time::Instant::now() + bound;
    let mut asleep_since: Option<std::time::Instant> = None;
    loop {
        if let Ok(answer) = rx.try_recv() {
            panic!("a record other than unload waits for room, and the fault got: {answer}");
        }
        let state = match std::fs::read_to_string(task.join("stat")) {
            // The state follows the closing parenthesis of the command name.
            Ok(stat) => stat
                .rfind(')')
                .and_then(|end| stat[end + 1..].split_whitespace().next())
                .unwrap_or("unparsed")
                .to_string(),
            Err(error) => format!("unreadable ({error})"),
        };
        if state == "S" {
            let since = *asleep_since.get_or_insert_with(std::time::Instant::now);
            if since.elapsed() >= held {
                if let Ok(answer) = rx.try_recv() {
                    panic!(
                        "a record other than unload waits for room, and the fault got: {answer}"
                    );
                }
                return;
            }
        } else {
            asleep_since = None;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the submitter did not stay asleep through {held:?} within {bound:?}, last read {state}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// **The subsystem's wire spellings are pinned, every case, and the organ and
/// its engine are distinct values.** The field is the record's attribution and
/// a consumer keys on the strings, so a variant rename or a serde-scheme
/// change that moved one silently would re-attribute history. The
/// organ-against-engine pair carries the claim of the #103 ruling: `spu` and
/// `spu_decoder` are two producing parties, the organ's residency facts and
/// the decode engine's model events, and a set that collapsed them would lose
/// the fact a reader of a model event wants first.
///
/// Perturbation: rename `SpuDecoder` to `Decoder`, or drop it, and this fails
/// naming the spelling. Watched by the pair below going through the same
/// serializer the recorder uses.
#[test]
fn the_subsystem_spellings_are_pinned_and_the_engine_is_not_the_organ() {
    let spelled = |subsystem: Subsystem| {
        let mut e = envelope(Kind::Load, None);
        e.subsystem = subsystem;
        serde_json::to_string(&e).expect("the envelope renders")
    };
    for (case, wire) in [
        (Subsystem::Admin, "\"subsystem\":\"admin\""),
        (Subsystem::Coordinator, "\"subsystem\":\"coordinator\""),
        (Subsystem::Spu, "\"subsystem\":\"spu\""),
        (Subsystem::SpuDecoder, "\"subsystem\":\"spu_decoder\""),
        (Subsystem::Gate, "\"subsystem\":\"gate\""),
        (Subsystem::Tool, "\"subsystem\":\"tool\""),
    ] {
        let line = spelled(case);
        assert!(line.contains(wire), "expected {wire} in {line}");
    }
    assert_ne!(
        spelled(Subsystem::Spu),
        spelled(Subsystem::SpuDecoder),
        "the organ and its engine are two attributions, which is the split's point"
    );
}

/// The classify pair admits with a turn and without one, per the charter's
/// adding text - a classify between turns belongs to no turn - and the
/// pairing is enforced: each kind takes exactly its own payload, and a
/// scored outcome under the request kind refuses.
#[test]
fn the_classify_pair_is_turn_optional_and_pairing_enforced() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let ask = || {
        Some(Payload::ClassifyRequest(weaver_trace::ClassifyAsk {
            content: "the recalled passage".into(),
        }))
    };
    let outcome = || {
        Some(Payload::ClassifyOutput(weaver_trace::ClassifyScored {
            labels: vec![("entailment".into(), 0.9), ("not_entailment".into(), 0.1)],
        }))
    };
    r.submit(event(Kind::ClassifyRequest, None, ask()))
        .expect("between turns, no turn");
    r.submit(event(Kind::ClassifyOutput, None, outcome()))
        .expect("the outcome follows");
    r.submit(event(Kind::ClassifyRequest, Some("t-1"), ask()))
        .expect("within a turn, the key rides");
    // **A refused classify authors no output at all**, per the charter's
    // clause of 2026-08-22: the refusal reaches the record under its own
    // kind and `classify.output` carries the scored labels alone.
    r.submit(event(
        Kind::Refusal,
        Some("t-1"),
        Some(Payload::Refusal(
            raw_payload("{\"seam\":\"classify\",\"refusal\":{\"refusal\":\"oversized\"}}").unwrap(),
        )),
    ))
    .expect("a refusal is the record's own fact, under the class's kind");
    assert!(
        r.submit(event(Kind::ClassifyRequest, None, outcome()))
            .is_err(),
        "the pairing is total"
    );
    assert!(
        r.submit(event(Kind::ClassifyOutput, None, None)).is_err(),
        "the outcome carries its account"
    );
}

/// **A consult's two kinds are turned and take their own payloads**, the
/// SPU's blocks spliced as they were spelled.
///
/// Perturbations: leave either out of the turn-required list, or license
/// either under the other's payload.
#[test]
fn the_consult_pair_is_turned_and_pairing_enforced() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let block = r#"{"b":1,"a":2}"#;
    let request = || {
        Some(Payload::ConsultRequest(weaver_trace::ConsultRequest {
            name: "second".into(),
            request: raw_payload(block).unwrap(),
        }))
    };
    let output = || {
        Some(Payload::ConsultOutput(weaver_trace::ConsultOutput {
            name: "second".into(),
            emission: "an answer".into(),
            finish: weaver_trace::Finish::Completed,
            resident: 3,
            capacity: 9,
            measurement: raw_payload(block).unwrap(),
            invalid_utf8: Vec::new(),
        }))
    };
    r.submit(event(Kind::ConsultRequest, Some("t-1"), request()))
        .expect("inside a turn");
    r.submit(event(Kind::ConsultOutput, Some("t-1"), output()))
        .expect("inside a turn");
    for (kind, payload) in [
        (Kind::ConsultRequest, request()),
        (Kind::ConsultOutput, output()),
    ] {
        assert!(r.submit(event(kind, None, payload)).is_err(), "{kind:?}");
    }
    assert!(
        r.submit(event(Kind::ConsultRequest, Some("t-1"), output()))
            .is_err()
    );
    assert!(
        r.submit(event(Kind::ConsultOutput, Some("t-1"), request()))
            .is_err()
    );
}

/// The system kind is real since its act, and turn-optional since the
/// prefix act: it admits under the message payload inside a turn, admits
/// with no turn because the seated identity prefix belongs to none, and the
/// wire spelling is the charter's dotted name.
///
/// **The asymmetry is the point and is asserted here rather than assumed.**
/// This test read `turn-required like its siblings` until the prefix act,
/// which moved this one kind and left the other three where they were, so
/// what it watches now is that the move was to one kind and not to the
/// message kinds as a class.
#[test]
fn the_system_kind_is_turn_optional_and_its_siblings_are_not() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let seq = r
        .submit(event(
            Kind::MessageSystem,
            Some("t-1"),
            Some(Payload::Message(
                raw_payload("{\"role\":\"system\",\"content\":[]}").unwrap(),
            )),
        ))
        .expect("admits inside a turn");
    assert!(seq.0 > 0);
    r.submit(event(
        Kind::MessageSystem,
        None,
        Some(Payload::Message(
            raw_payload("{\"role\":\"system\",\"content\":[]}").unwrap(),
        )),
    ))
    .expect("and admits with no turn, the seated prefix belonging to none");
    for sibling in [
        Kind::MessageUser,
        Kind::MessageAssistant,
        Kind::MessageToolResult,
    ] {
        assert!(
            r.submit(event(
                sibling,
                None,
                Some(Payload::Message(raw_payload("{}").unwrap())),
            ))
            .is_err(),
            "the other message kinds are turn-required as they were"
        );
    }
    r.drain().unwrap();
    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert!(out.contains("\"message.system\""), "the dotted spelling");
}

/// **The `load` event carries the tee's election, written whole**, per
/// `weaver-trace-Spec` section 3
/// (`trace-load-carries-the-tee-election`): a payload rendered under a
/// non-default election carries the rule back off the canonical form, in
/// the shape the tee applied it in, so a replay stops guessing which
/// projection built the state. Perturbation: drop the member from the
/// shape and this fails.
#[test]
fn the_load_carries_the_tee_election() {
    let (mut r, path) = recorder();
    r.submit(event(
        Kind::Load,
        None,
        Some(Payload::Elections(Box::new(weaver_trace::Elections {
            beside: None,
            loops: Vec::new(),
            residual_readout: false,
            field: None,
            surprisal: false,
            tee: Some(weaver_trace::Election {
                all_kinds: false,
                keys: vec![weaver_trace::ElectedKind {
                    kind: "turn.closed".into(),
                    paths: vec!["close".into()],
                }],
                carried: Vec::new(),
            }),
            state_member: false,
            declaration: Default::default(),
            lineage: None,
            reset: None,
            stack: Default::default(),
            boundary: None,
            cause: weaver_trace::Cause { uid: 0 },
            library_path: None,
            state_store: Default::default(),
            composer: weaver_trace::LoopIdentity::compiled("test"),
            schema: None,
            turn_context: weaver_trace::TurnContext::Continuous,
            runner: None,
            shell_con: None,
            changes: None,
            files: None,
        }))),
    ))
    .unwrap();
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert!(
        out.contains(concat!(
            "\"tee\":{\"all_kinds\":false,",
            "\"keys\":[{\"kind\":\"turn.closed\",\"paths\":[\"close\"]}],",
            "\"carried\":[]}"
        )),
        "{out}"
    );
}

/// **The surprisal's election is written even when declined.** Charter
/// section 3.1 names each election individually so a record's posture is
/// recoverable from the record, and this one is the first that can be
/// absent while the reading it governs is present: every record written
/// before 2026-08-21 carries the surprisal vector and no flag beside it.
/// Absent, false, and true are therefore three states, and only an
/// explicit `false` separates a declined election from a record older than
/// the election.
///
/// Perturbation: give `surprisal` a `skip_serializing_if` that drops the
/// false, and the declined case becomes indistinguishable from the old
/// record. Watched under exactly that.
#[test]
fn a_declined_surprisal_election_is_written_down() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(
        Kind::Load,
        None,
        Some(Payload::Elections(Box::new(weaver_trace::Elections {
            beside: None,
            loops: Vec::new(),
            residual_readout: false,
            field: None,
            surprisal: true,
            tee: Some(weaver_trace::Election::default()),
            state_member: false,
            declaration: Default::default(),
            lineage: None,
            reset: None,
            stack: Default::default(),
            boundary: None,
            cause: weaver_trace::Cause { uid: 0 },
            library_path: None,
            state_store: Default::default(),
            composer: weaver_trace::LoopIdentity::compiled("test"),
            schema: None,
            turn_context: weaver_trace::TurnContext::Continuous,
            runner: None,
            shell_con: None,
            changes: None,
            files: None,
        }))),
    ))
    .unwrap();
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines[0].contains("\"surprisal\":false"),
        "the declined election is on the wire: {}",
        lines[0]
    );
    assert!(
        lines[1].contains("\"surprisal\":true"),
        "and so is the standing one: {}",
        lines[1]
    );
    assert!(
        !lines[0].contains("\"field\""),
        "while the field's absence stays an absence, the two elections \
         shaped differently on purpose"
    );
}

/// **An elision refuses a turn rather than merely not needing one.** It is
/// asked between turns on the flush's ground, so a turn on one is a
/// malformed submission and not a posture, which is the distinction
/// `turn_forbidden` draws and `turn_required` cannot: a kind that is merely
/// turn-optional admits both.
///
/// Perturbation: move `Kind::Elision` out of `turn_forbidden` and leave it
/// turn-optional, and the turn-bearing submission below is admitted.
/// Watched under exactly that move.
#[test]
fn an_elision_refuses_a_turn() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let span = || {
        Some(Payload::Elision(weaver_trace::ElisionSpan {
            from: 41,
            to: 57,
            resident_before: 1237,
            resident_after: 1221,
            scale: None,
        }))
    };
    r.submit(event(Kind::Elision, None, span()))
        .expect("a turnless elision is the ordinary case");
    assert!(
        r.submit(event(Kind::Elision, Some("t-1"), span())).is_err(),
        "an elision carrying a turn is refused rather than admitted"
    );
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    let elisions: Vec<&str> = out.lines().filter(|l| l.contains("\"elision\"")).collect();
    assert_eq!(elisions.len(), 1, "only the turnless one reached the sink");
    assert!(
        elisions[0].contains("\"from\":41") && elisions[0].contains("\"to\":57"),
        "and it carries the span it removed: {}",
        elisions[0]
    );
}

/// **A recall carries a turn only from the relay's port, pairs only with its
/// own account, and names the returned events by identity alone**, per
/// `weaver-trace-Spec` section 3's recall clause and its clause of 2026-12-02
/// that a loop's recall inside a pass carries the pass's turn. The account renders the ask and the identities in declared
/// order with an absent turn omitted, so a reader grouping by turn reads it
/// without a second lookup and a returned event's content stays where it
/// already stands in the record. A replay's whole-session answer renders its
/// two bounds and the count after them, and a partial one carries no count.
///
/// Perturbations: drop the port check from `admit` and the turned identity
/// recall is admitted; put `Kind::Recall` back in `turn_forbidden` and the
/// turned recall of the relay's verb refuses; drop its row from
/// `pairing_licensed` and the turnless one refuses; pair it with a flush's
/// counts in the row instead and the mismatched submission is admitted.
#[test]
fn a_recall_carries_a_turn_from_the_relay_port_alone_and_names_what_answered() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let account = || {
        Some(Payload::Recall(weaver_trace::RecallAccount {
            ask: weaver_trace::RecallAsk {
                verb: weaver_trace::RecallVerb::Recall,
                last_turns: Some(4),
            },
            returned: vec![
                weaver_trace::RecalledIdentity {
                    run: "r-0".into(),
                    turn: None,
                    sequence: "7".into(),
                    kind: "message.system".into(),
                },
                weaver_trace::RecalledIdentity {
                    run: "r-1".into(),
                    turn: Some("t-36".into()),
                    sequence: "250".into(),
                    kind: "message.assistant".into(),
                },
            ],
            count: None,
            seated: None,
        }))
    };
    r.submit(event(Kind::Recall, None, account()))
        .expect("a turnless recall with its account is the ordinary case");
    r.submit(event(Kind::Recall, Some("t-37"), account()))
        .expect("a loop's recall asked in a pass carries the pass's turn");
    for verb in [
        weaver_trace::RecallVerb::Identity,
        weaver_trace::RecallVerb::Replay,
    ] {
        let Some(Payload::Recall(mut other)) = account() else {
            unreachable!("the account is a recall's")
        };
        other.ask.verb = verb;
        assert!(
            matches!(
                r.submit(event(
                    Kind::Recall,
                    Some("t-37"),
                    Some(Payload::Recall(other))
                )),
                Err(Failure::RefusedOnSubmit {
                    reason: SubmitRefusal::PayloadMalformed
                })
            ),
            "a turned {verb:?} recall is not the relay port's and is refused"
        );
    }
    let counts = Some(Payload::Flush(weaver_trace::FlushCounts {
        keep: 712,
        resident_before: 27196,
        resident_after: 712,
        scale: None,
    }));
    assert!(
        r.submit(event(Kind::Recall, None, counts)).is_err(),
        "a recall carrying another kind's payload is refused"
    );
    assert!(
        r.submit(event(Kind::Recall, None, None)).is_err(),
        "and a recall carrying nothing is refused"
    );
    // A whole-session answer: its bounds and the count, after `returned`.
    r.submit(event(
        Kind::Recall,
        None,
        Some(Payload::Recall(weaver_trace::RecallAccount {
            ask: weaver_trace::RecallAsk {
                verb: weaver_trace::RecallVerb::Replay,
                last_turns: None,
            },
            returned: vec![
                weaver_trace::RecalledIdentity {
                    run: "r-1".into(),
                    turn: None,
                    sequence: "0".into(),
                    kind: "load".into(),
                },
                weaver_trace::RecalledIdentity {
                    run: "r-1".into(),
                    turn: Some("t-37".into()),
                    sequence: "262".into(),
                    kind: "turn.closed".into(),
                },
            ],
            count: Some(263),
            seated: None,
        })),
    ))
    .expect("a replay's account is the same kind");
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    let recalls: Vec<&str> = out.lines().filter(|l| l.contains("\"recall\"")).collect();
    assert_eq!(
        recalls.len(),
        3,
        "only the three well-formed recalls reached the sink"
    );
    let line: serde_json::Value = serde_json::from_str(recalls[0]).expect("the line parses");
    assert!(line.get("turn").is_none(), "belonging to no turn");
    let turned: serde_json::Value = serde_json::from_str(recalls[1]).expect("the line parses");
    assert_eq!(
        turned["turn"], "t-37",
        "the relay's recall keeps its pass's turn"
    );
    // Read from the line's own bytes rather than a parsed value, which
    // would sort the members and hide the declared order.
    assert!(
        recalls[0].contains(concat!(
            r#""payload":{"ask":{"verb":"recall","last_turns":4},"returned":["#,
            r#"{"run":"r-0","sequence":"7","kind":"message.system"},"#,
            r#"{"run":"r-1","turn":"t-36","sequence":"250","kind":"message.assistant"}]}"#
        )),
        "the ask and the identities, in declared order, and no pairs: {}",
        recalls[0]
    );
    assert!(
        recalls[2].contains(concat!(
            r#""payload":{"ask":{"verb":"replay"},"returned":["#,
            r#"{"run":"r-1","sequence":"0","kind":"load"},"#,
            r#"{"run":"r-1","turn":"t-37","sequence":"262","kind":"turn.closed"}],"#,
            r#""count":263}"#
        )),
        "a whole-session answer by its bounds and its count: {}",
        recalls[2]
    );
}

/// **A restored message is turnless and carries the message whole**, per
/// `weaver-trace-Spec` section 3's restored-prefix clause: a restoring
/// load's conversation is seated ahead of every turn, so the kind belongs to
/// none, and its payload is the message the harness rendered, role and
/// content, spliced as the identity's is. The four turned message kinds are
/// not moved by it, and a user message with no turn still refuses.
///
/// Perturbations: take `Kind::MessageRestored` out of `turn_forbidden` and
/// the turn-bearing submission is admitted; drop it from the message row of
/// `pairing_licensed` and the turnless one refuses. Watched under each.
#[test]
fn a_restored_message_is_turnless_and_carries_the_message_whole() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let message = || {
        Some(Payload::Message(
            raw_payload(r#"{"role":"user","content":[{"type":"text","text":"hello"}]}"#).unwrap(),
        ))
    };
    r.submit(event(Kind::MessageRestored, None, message()))
        .expect("a turnless restored message is the ordinary case");
    assert!(
        r.submit(event(Kind::MessageRestored, Some("t-1"), message()))
            .is_err(),
        "a restored message carrying a turn is refused rather than admitted"
    );
    assert!(
        r.submit(event(Kind::MessageRestored, None, None)).is_err(),
        "a restored message carrying nothing is refused"
    );
    let counts = Some(Payload::Flush(weaver_trace::FlushCounts {
        keep: 712,
        resident_before: 27196,
        resident_after: 712,
        scale: None,
    }));
    assert!(
        r.submit(event(Kind::MessageRestored, None, counts))
            .is_err(),
        "and one carrying another kind's payload is refused"
    );
    assert!(
        r.submit(event(Kind::MessageUser, None, message())).is_err(),
        "the turned user kind still refuses a message with no turn"
    );
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    let restored: Vec<&str> = out
        .lines()
        .filter(|l| l.contains(r#""kind":"message.restored""#))
        .collect();
    assert_eq!(
        restored.len(),
        1,
        "only the well-formed one reached the sink"
    );
    let line: serde_json::Value = serde_json::from_str(restored[0]).expect("the line parses");
    assert!(line.get("turn").is_none(), "belonging to no turn");
    assert!(
        restored[0]
            .contains(r#""payload":{"role":"user","content":[{"type":"text","text":"hello"}]}"#),
        "the message whole, role and content: {}",
        restored[0]
    );
}

/// **A save point is turnless and carries its own payload**, per
/// `weaver-trace-Spec` section 10 (#99 area 3, R01 and R04): it is taken at
/// the leave or between turns, so a turn on it is refused, and an absent or
/// foreign payload is refused as for every licensed kind.
///
/// Perturbations: take `Kind::SavePoint` out of `turn_forbidden` and the
/// turned submission is admitted; let `pairing_licensed` admit any payload
/// for it and the foreign one is admitted.
#[test]
fn a_save_point_is_turnless_and_carries_its_own_payload() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let taken = || {
        Some(Payload::SavePoint(weaver_trace::SavePointTaken {
            save_point: "ab".into(),
            run: "r-0".into(),
            sequence: 5,
            turn: 1,
            name: "ab.save-point".into(),
            cause: None,
            files: None,
        }))
    };
    r.submit(event(Kind::SavePoint, None, taken()))
        .expect("a turnless save point with its report is the ordinary case");
    assert!(
        r.submit(event(Kind::SavePoint, Some("t-3"), taken()))
            .is_err(),
        "a save point carrying a turn is refused"
    );
    assert!(
        r.submit(event(Kind::SavePoint, None, None)).is_err(),
        "a save point carrying nothing is refused"
    );
    let counts = Some(Payload::Flush(weaver_trace::FlushCounts {
        keep: 712,
        resident_before: 27196,
        resident_after: 712,
        scale: None,
    }));
    assert!(
        r.submit(event(Kind::SavePoint, None, counts)).is_err(),
        "and one carrying another kind's payload is refused"
    );
    r.drain().unwrap();
}

/// **A score is turnless and carries the verdict and the ratio's terms**, per
/// `weaver-trace-Spec` section 3's score clause (#523). The predicate and
/// whether it held render in declared order, the ratio as its two integer
/// terms where the task supplies a denominator, and nothing where it does not,
/// so an absent ratio is never read as a zero or a one.
///
/// Perturbations: take `Kind::Score` out of `turn_forbidden` and the turned
/// submission is admitted; drop its row from `pairing_licensed` and the
/// turnless one refuses. Watched under each.
#[test]
fn a_score_is_turnless_and_carries_the_verdict_and_its_terms() {
    let (mut r, path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let scored = |ratio: Option<weaver_trace::ScoreRatio>| {
        Some(Payload::Score(weaver_trace::TaskScore {
            predicate: "reached-the-goal".into(),
            passed: true,
            ratio,
        }))
    };
    let terms = || {
        Some(weaver_trace::ScoreRatio {
            measured: 14,
            denominator: 11,
        })
    };
    r.submit(event(Kind::Score, None, scored(terms())))
        .expect("a turnless score with its terms is the ordinary case");
    r.submit(event(Kind::Score, None, scored(None)))
        .expect("and one whose task supplies no denominator");
    assert!(
        r.submit(event(Kind::Score, Some("t-3"), scored(terms())))
            .is_err(),
        "a score carrying a turn is refused rather than admitted"
    );
    assert!(
        r.submit(event(Kind::Score, None, None)).is_err(),
        "a score carrying nothing is refused"
    );
    let counts = Some(Payload::Flush(weaver_trace::FlushCounts {
        keep: 712,
        resident_before: 27196,
        resident_after: 712,
        scale: None,
    }));
    assert!(
        r.submit(event(Kind::Score, None, counts)).is_err(),
        "and one carrying another kind's payload is refused"
    );
    r.drain().unwrap();

    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    let scores: Vec<&str> = out
        .lines()
        .filter(|l| l.contains(r#""kind":"score""#))
        .collect();
    assert_eq!(
        scores.len(),
        2,
        "only the two well-formed scores reached the sink"
    );
    let line: serde_json::Value = serde_json::from_str(scores[0]).expect("the line parses");
    assert!(line.get("turn").is_none(), "belonging to no turn");
    assert!(
        scores[0].contains(concat!(
            r#""payload":{"predicate":"reached-the-goal","passed":true,"#,
            r#""ratio":{"measured":14,"denominator":11}}"#
        )),
        "the verdict and the ratio's two terms, in declared order: {}",
        scores[0]
    );
    assert!(
        scores[1].contains(r#""payload":{"predicate":"reached-the-goal","passed":true}"#),
        "and no ratio where the task supplied no denominator: {}",
        scores[1]
    );
}

/// **A submission that lands answers `Ok` whatever the queue holds**, per
/// `weaver-trace-Spec` section 9 as of 2026-08-22, and the depth is a
/// reading taken from the recorder rather than an answer to a submission.
///
/// The property that makes this the right shape: past the mark, the event is
/// in the working structure and the answer is `Ok`. Before this act the same
/// event produced `Err`, so a caller could not act on pressure without also
/// treating a recorded event as a lost one.
///
/// Perturbation: return `Err` past the mark again and the first assertion
/// fires on a submission whose event is in the structure beside it.
#[test]
fn a_submission_past_the_mark_still_answers_ok() {
    use weaver_trace::HIGH_WATER_MARK;
    let (reader, pipe_writer) = std::io::pipe().expect("pipe");
    let mut r = Recorder::receive(
        OwnedFd::from(pipe_writer),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();

    let mut submitted = 1usize;
    while !r.pressure().over_mark && submitted < 4 * HIGH_WATER_MARK {
        r.submit(event(
            Kind::Fault,
            None,
            Some(Payload::Fault(raw_payload("{\"kind\":\"stub\"}").unwrap())),
        ))
        .expect("a submission that lands answers Ok");
        submitted += 1;
    }
    assert!(r.pressure().over_mark, "the mark was crossed");

    // The one that matters: past the mark, still Ok, and in the structure.
    let before = r.structure().len();
    r.submit(event(
        Kind::Fault,
        None,
        Some(Payload::Fault(raw_payload("{\"kind\":\"stub\"}").unwrap())),
    ))
    .expect("a submission past the mark answers Ok because its event landed");
    assert_eq!(
        r.structure().len(),
        before + 1,
        "and the event it answered for is in the structure"
    );
    assert!(
        r.pressure().queued > HIGH_WATER_MARK,
        "the depth is readable and says what it holds"
    );

    drop(reader);
    let _ = r.drain();
}

/// **The `load` event names its loop and its member**, per `weaver-trace-Spec`
/// section 3 (`trace-load-names-its-loop-and-its-member`): a payload rendered
/// with a file-backed composer and a standing member reads both back off the
/// canonical form, the digest and the path included, and a compiled loop
/// renders no file and no digest rather than empty ones.
///
/// Perturbation: skip either member's serialization and this fails, on the
/// same ground as the tee's watch: a member that serializes is easy to lose
/// and losing it is silent.
#[test]
fn the_load_names_its_loop_and_its_member() {
    let rendered = serde_json::to_value(weaver_trace::Elections {
        beside: None,
        loops: Vec::new(),
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: Some(weaver_trace::Election::default()),
        state_member: true,
        declaration: "ab".repeat(32),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: weaver_trace::StoreIdentity {
            engine: "sqlite".into(),
        },
        composer: weaver_trace::LoopIdentity::file(
            "pyworker",
            std::path::Path::new("/usr/local/libexec/weaver/loops/dev_loop.py"),
            Some("ab".repeat(32)),
        ),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con: None,
        changes: None,
        files: None,
    })
    .expect("renders");
    assert_eq!(rendered["state_member"], serde_json::json!(true));
    assert_eq!(
        rendered["state_store"],
        serde_json::json!({"engine": "sqlite"}),
        "the load names the store the member stands on by its engine alone"
    );
    assert_eq!(
        rendered["composer"]["binary"],
        serde_json::json!("pyworker")
    );
    assert_eq!(
        rendered["composer"]["file"],
        serde_json::json!("/usr/local/libexec/weaver/loops/dev_loop.py")
    );
    assert_eq!(
        rendered["composer"]["sha256"],
        serde_json::json!("ab".repeat(32))
    );

    let compiled =
        serde_json::to_value(weaver_trace::LoopIdentity::compiled("worker")).expect("renders");
    assert_eq!(
        compiled,
        serde_json::json!({"binary": "worker"}),
        "no file and no digest, not empty ones"
    );
    let absent = serde_json::to_value(weaver_trace::Elections {
        beside: None,
        loops: Vec::new(),
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: None,
        state_member: false,
        declaration: Default::default(),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::compiled("worker"),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con: None,
        changes: None,
        files: None,
    })
    .expect("renders");
    assert_eq!(
        absent["state_member"],
        serde_json::json!(false),
        "false is written, not omitted"
    );
    assert!(
        absent.get("loops").is_none(),
        "no loop laid, as on every diagnostic run, writes no member"
    );
}

/// **trace Spec section 3 lists `Elections` in the order the record writes
/// it** (the Planner's review of #879): the struct's members in source order
/// are the order `Serialize` writes them, and the Spec's listing names the
/// same members in the same order. Perturbation: move a member in either
/// listing, and this fails.
#[test]
fn the_spec_lists_elections_in_the_order_the_record_writes_it() {
    let members = |text: &str| -> Vec<String> {
        let start = text.find("pub struct Elections {").expect("the listing");
        let end = start + text[start..].find("\n}").expect("its end");
        text[start..end]
            .lines()
            .skip(1)
            .filter_map(|line| line.trim().strip_prefix("pub "))
            .filter_map(|line| line.split(':').next())
            .map(str::to_string)
            .collect()
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let code = std::fs::read_to_string(root.join("src/event.rs")).expect("event.rs");
    let spec =
        std::fs::read_to_string(root.join("../../docs/crates/weaver-trace/weaver-trace-Spec.md"))
            .expect("the Spec");
    let written = members(&code);
    assert!(written.len() > 10, "{written:?}");
    assert_eq!(members(&spec), written);
}

/// **The `load` event names shell-con's interpreter and tree**, per
/// `weaver-trace-Spec` section 3 on the operator's approval of 2026-12-21:
/// `shell_con` carries `interpreter` and `tree_sha256`, and where no grant was
/// carried no member is written, never null. Perturbation: drop the
/// member's skip, or spell a field otherwise, and a row fails.
#[test]
fn the_load_names_the_shell_con_where_granted() {
    let elections = |shell_con| weaver_trace::Elections {
        beside: None,
        loops: Vec::new(),
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: None,
        state_member: false,
        declaration: Default::default(),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::compiled("worker"),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con,
        changes: None,
        files: None,
    };
    let granted = serde_json::to_value(elections(Some(weaver_trace::ShellConIdentity {
        interpreter: "/nonexistent/python3".into(),
        tree_sha256: "cd".repeat(32),
    })))
    .expect("renders");
    assert_eq!(
        granted["shell_con"],
        serde_json::json!({"interpreter": "/nonexistent/python3", "tree_sha256": "cd".repeat(32)})
    );
    let absent = serde_json::to_value(elections(None)).expect("renders");
    assert!(
        absent.get("shell_con").is_none(),
        "no grant writes no member: {absent}"
    );
}

/// **A `load` of an earlier time stays readable** (`weaver-trace-Spec` section
/// 3): `runner` is the member shell-con's identity was written under, which
/// the shape keeps and no build writes. The line is one the earlier build
/// wrote. The tee reads it, and the shape holds each of its members.
/// Perturbation: skip `runner` in serialization and the shape writes a line
/// without it.
#[test]
fn a_load_that_names_runner_still_reads() {
    let earlier = concat!(
        r#"{"session":"s-1","run":"r-1","sequence":"0","kind":"load","#,
        r#""subsystem":"coordinator","wall_ms":1754400000000,"#,
        r#""monotonic_ns":"9007199254740993","payload":{"residual_readout":false,"#,
        r#""surprisal":false,"state_member":false,"state_store":{"engine":""},"#,
        r#""declaration":"","composer":{"binary":"test"},"#,
        r#""tee":{"all_kinds":true,"keys":[],"carried":[]},"stack":{},"cause":{"uid":0},"#,
        r#""turn_context":"continuous","runner":{"interpreter":"/nonexistent/python3","#,
        r#""tree_sha256":"cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd"}}}"#
    );
    let frame = weaver_trace::distill(
        earlier,
        &weaver_trace::Election {
            all_kinds: false,
            keys: vec![weaver_trace::ElectedKind {
                kind: "load".into(),
                paths: vec!["runner.interpreter".into()],
            }],
            carried: Vec::new(),
        },
    )
    .expect("an elected kind distills");
    assert!(frame.contains("/nonexistent/python3"), "{frame}");

    let (mut r, path) = recorder();
    let Payload::Elections(mut load) = elections() else {
        panic!("the fixture is a load");
    };
    load.runner = Some(weaver_trace::ShellConIdentity {
        interpreter: "/nonexistent/python3".into(),
        tree_sha256: "cd".repeat(32),
    });
    r.submit(event(Kind::Load, None, Some(Payload::Elections(load))))
        .unwrap();
    r.drain().unwrap();
    let mut out = String::new();
    File::open(&path).unwrap().read_to_string(&mut out).unwrap();
    assert_eq!(out.trim_end(), earlier);
}

/// **The `load` event names every laid loop**, per `weaver-trace-Spec`
/// section 3 (several loops, by name): `loops` after `composer`, each loop
/// by name, wire file, digest and decode cap in that order, in the order
/// carried. Perturbation: skip the member, or reorder a loop's members, and
/// this fails.
#[test]
fn the_load_names_every_laid_loop() {
    let rendered = serde_json::to_string(&weaver_trace::Elections {
        beside: None,
        loops: vec![
            weaver_trace::LaidLoopIdentity {
                name: "default".into(),
                file: "/etc/weaver/a1/loop/default.py".into(),
                sha256: "ab".repeat(32),
                max_decodes: 8,
            },
            weaver_trace::LaidLoopIdentity {
                name: "triage".into(),
                file: "/etc/weaver/a1/loop/triage.py".into(),
                sha256: "cd".repeat(32),
                max_decodes: 3,
            },
        ],
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: None,
        state_member: true,
        declaration: Default::default(),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::file(
            "pyworker",
            std::path::Path::new("/etc/weaver/a1/loop/default.py"),
            Some("ab".repeat(32)),
        ),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con: None,
        changes: None,
        files: None,
    })
    .expect("renders");
    let loops = format!(
        r#""loops":[{{"name":"default","file":"/etc/weaver/a1/loop/default.py","sha256":"{}","max_decodes":8}},{{"name":"triage","file":"/etc/weaver/a1/loop/triage.py","sha256":"{}","max_decodes":3}}]"#,
        "ab".repeat(32),
        "cd".repeat(32)
    );
    let at = rendered.find(&loops).expect("the loops member, whole");
    assert!(
        rendered.find(r#""composer":"#).expect("composer") < at,
        "loops follows composer: {rendered}"
    );
}

/// **The `load` event names the run's turn-context election**, per
/// `weaver-trace-Spec` section 3 (#423): `continuous` or `independent`,
/// written on every load beside the store, so a reader knows whether a turn's
/// context was the prefix and its own request or the session's accumulation.
/// Written even where it is the default, absent meaning only that the record
/// predates the election.
///
/// Perturbation: skip the member's serialization, or serialize it only where
/// it is not the default, and this fails. Watched to fail under both.
#[test]
fn the_load_names_its_turn_context() {
    for (elected, spelled) in [
        (weaver_trace::TurnContext::Continuous, "continuous"),
        (weaver_trace::TurnContext::Independent, "independent"),
    ] {
        let Payload::Elections(mut payload) = elections() else {
            unreachable!("the helper builds elections");
        };
        payload.turn_context = elected;
        let rendered = serde_json::to_value(&*payload).expect("renders");
        assert_eq!(
            rendered["turn_context"],
            serde_json::json!(spelled),
            "{spelled} is written, the default included"
        );
    }
}

/// **`forced_by` is absent from a payload no force joined, and `release` absent
/// only where the release was not recorded**, per `weaver-trace-Spec` section 3
/// (the lifecycle act): each is optional at the read, never written null.
/// Perturbation: drop `skip_serializing_if` from either member and the bare
/// rendering gains a null.
#[test]
fn forced_by_and_release_render_only_where_they_hold() {
    let bare = serde_json::to_value(weaver_trace::UnloadClose {
        grant_surface: None,
        cause: Some(weaver_trace::Cause { uid: 1000 }),
        forced: false,
        forced_by: None,
        release: None,
    })
    .expect("renders");
    assert_eq!(
        bare,
        serde_json::json!({"cause": {"uid": 1000}, "forced": false})
    );
    let joined = serde_json::to_value(weaver_trace::UnloadClose {
        grant_surface: None,
        cause: Some(weaver_trace::Cause { uid: 1000 }),
        forced: true,
        forced_by: Some(weaver_trace::Cause { uid: 0 }),
        release: Some(weaver_trace::Release {
            spu: weaver_trace::ReleaseOutcome::Confirmed,
            member: Some(weaver_trace::MemberRelease::Closed),
        }),
    })
    .expect("renders");
    assert_eq!(
        joined,
        serde_json::json!({
            "cause": {"uid": 1000},
            "forced": true,
            "forced_by": {"uid": 0},
            "release": {"spu": "confirmed", "member": "closed"}
        })
    );
    let memberless = serde_json::to_value(weaver_trace::Release {
        spu: weaver_trace::ReleaseOutcome::Unconfirmed,
        member: None,
    })
    .expect("renders");
    assert_eq!(memberless, serde_json::json!({"spu": "unconfirmed"}));
}

/// **A turn the unload ended closes `Stopped { reason: unload }`**, per
/// `weaver-trace-Spec` section 3 (the lifecycle act).
#[test]
fn a_stop_for_an_unload_renders_unload() {
    assert_eq!(
        serde_json::to_value(weaver_trace::StopReason::Unload).expect("renders"),
        serde_json::json!("unload")
    );
}

/// **An unrecovered call is turned and carries its own payload**, per
/// `weaver-trace-Spec` sections 3 and 10 on the operator's ruling of
/// 2026-10-13 (#31): an emission belongs to the turn that drew it, so a
/// turnless one is refused, and an absent or foreign payload is refused as
/// for every licensed kind.
///
/// Perturbations: move `Kind::ModelUnrecoveredCall` to the turn-optional arm
/// of `turn_required` and the turnless submission is admitted; let
/// `pairing_licensed` admit any payload for it and the foreign one is.
#[test]
fn an_unrecovered_call_is_turned_and_carries_its_own_payload() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let report = || {
        Some(Payload::UnrecoveredCall(
            serde_json::value::RawValue::from_string(
                r#"{"fragment":"<tool_call>{","reason":{"case":"unclosed"},"grammar":{"family":"qwen2","open":"<tool_call>","close":"</tool_call>"}}"#
                    .to_string(),
            )
            .unwrap(),
        ))
    };
    r.submit(event(Kind::ModelUnrecoveredCall, Some("t-1"), report()))
        .expect("a turned report is the ordinary case");
    assert!(
        r.submit(event(Kind::ModelUnrecoveredCall, None, report()))
            .is_err(),
        "an unrecovered call carrying no turn is refused"
    );
    assert!(
        r.submit(event(Kind::ModelUnrecoveredCall, Some("t-1"), None))
            .is_err(),
        "an unrecovered call carrying nothing is refused"
    );
    let counts = Some(Payload::Flush(weaver_trace::FlushCounts {
        keep: 712,
        resident_before: 27196,
        resident_after: 712,
        scale: None,
    }));
    assert!(
        r.submit(event(Kind::ModelUnrecoveredCall, Some("t-1"), counts))
            .is_err(),
        "and one carrying another kind's payload is refused"
    );
    r.drain().unwrap();
}

/// **A flush is turn-optional and carries its `keep`**, per
/// `weaver-trace-Spec` section 3 as of 2026-12-02: a loop's flush asked in a
/// pass carries the pass's turn, loop 0's own flushes carry none, and the
/// payload renders `keep` first, then the two resident counts, then the
/// scale of the context it cut (`null` on a base-only load, SCL-4).
///
/// Perturbations: put `Kind::Flush` back in `turn_forbidden` and the turned
/// flush refuses; drop `keep` from `FlushCounts` and the rendering assertion
/// fails to compile against the payload this test builds.
#[test]
fn a_flush_is_turn_optional_and_carries_its_keep() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let counts = || {
        Some(Payload::Flush(weaver_trace::FlushCounts {
            keep: 712,
            resident_before: 27196,
            resident_after: 712,
            scale: None,
        }))
    };
    r.submit(event(Kind::Flush, None, counts()))
        .expect("loop 0's flush is turnless");
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.submit(event(Kind::Flush, Some("t-1"), counts()))
        .expect("a loop's flush in a pass carries the pass's turn");
    let lines: Vec<String> = r
        .structure()
        .by_kind(Kind::Flush)
        .map(|record| record.line.to_string())
        .collect();
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert!(
            line.contains(
                "\"payload\":{\"keep\":712,\"resident_before\":27196,\"resident_after\":712,\"scale\":null}"
            ),
            "keep first, then the counts, then the scale: {line}"
        );
    }
    assert!(!lines[0].contains("\"turn\""), "{}", lines[0]);
    assert!(lines[1].contains("\"turn\":\"t-1\""), "{}", lines[1]);
}

/// A `loop.ask` payload with the given forms.
fn loop_ask(
    arguments: Option<&str>,
    arguments_digest: bool,
    value: Option<&str>,
    value_digest: bool,
) -> Payload {
    Payload::LoopAsk(weaver_trace::LoopAsk {
        ask: "fullness".into(),
        tag: 3,
        arguments: arguments.map(|a| raw_payload(a).unwrap()),
        arguments_sha256: arguments_digest.then(|| "a".repeat(64)),
        arguments_bytes: arguments_digest.then_some(9),
        value: value.map(|v| raw_payload(v).unwrap()),
        value_sha256: value_digest.then(|| "b".repeat(64)),
        value_bytes: value_digest.then_some(11),
        written: None,
        translate_ns: None,
        script_ns: None,
        origin: None,
    })
}

/// **`loop.ask` is turned, pairs with its own payload, and carries exactly one
/// form of each of its arguments and its value**, per `weaver-trace-Spec`
/// section 3: whole, or by sha256 and byte length, never both and never
/// neither, and never half a digest.
///
/// Perturbations: drop the `forms_hold` check from `admit` and every
/// malformed combination is admitted; drop `Kind::LoopAsk` from
/// `turn_required` and the turnless one is admitted; drop its pairing row and
/// the well-formed one refuses.
#[test]
fn a_loop_ask_is_turned_and_carries_one_form_of_each() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.submit(event(
        Kind::LoopAsk,
        Some("t-1"),
        Some(loop_ask(Some("{}"), false, Some("null"), false)),
    ))
    .expect("whole arguments and a whole value");
    r.submit(event(
        Kind::LoopAsk,
        Some("t-1"),
        Some(loop_ask(Some("{}"), false, None, true)),
    ))
    .expect("whole arguments and a digested value");
    r.submit(event(
        Kind::LoopAsk,
        Some("t-1"),
        Some(loop_ask(None, true, None, true)),
    ))
    .expect("both digested");
    let line = r
        .structure()
        .by_kind(Kind::LoopAsk)
        .next()
        .unwrap()
        .line
        .to_string();
    assert!(
        line.contains("\"kind\":\"loop.ask\"")
            && line.contains(
                "\"payload\":{\"ask\":\"fullness\",\"tag\":3,\"arguments\":{},\"value\":null}"
            ),
        "{line}"
    );
    for (arguments, arguments_digest, value, value_digest, what) in [
        (
            Some("{}"),
            true,
            Some("null"),
            false,
            "arguments in both forms",
        ),
        (
            None,
            false,
            Some("null"),
            false,
            "arguments in neither form",
        ),
        (
            Some("{}"),
            false,
            Some("null"),
            true,
            "the value in both forms",
        ),
        (Some("{}"), false, None, false, "the value in neither form"),
    ] {
        assert!(
            matches!(
                r.submit(event(
                    Kind::LoopAsk,
                    Some("t-1"),
                    Some(loop_ask(arguments, arguments_digest, value, value_digest)),
                )),
                Err(Failure::RefusedOnSubmit {
                    reason: SubmitRefusal::PayloadMalformed
                })
            ),
            "{what} is refused"
        );
    }
    let mut half = loop_ask(Some("{}"), false, None, true);
    if let Payload::LoopAsk(asked) = &mut half {
        asked.value_bytes = None;
    }
    assert!(
        r.submit(event(Kind::LoopAsk, Some("t-1"), Some(half)))
            .is_err(),
        "a digest without its length is refused"
    );
    assert!(
        matches!(
            r.submit(event(
                Kind::LoopAsk,
                None,
                Some(loop_ask(Some("{}"), false, Some("null"), false)),
            )),
            Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::RequiredFieldAbsent { .. }
            })
        ),
        "a loop.ask outside a turn is refused"
    );
    assert!(
        r.submit(event(Kind::LoopAsk, Some("t-1"), started()))
            .is_err(),
        "another kind's payload is refused"
    );
}

/// **A `loop.ask` line past `LOOP_ASK_LINE_BOUND` is refused before it is
/// sequenced**, per `weaver-trace-Spec` section 3: the forms are the author's
/// to pick against the bound, and the recorder holds the line to it.
///
/// Perturbation: drop the bound check from `submit` and the long line is
/// admitted, its sequence taken.
#[test]
fn a_loop_ask_line_past_its_bound_is_refused_unsequenced() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let long = format!("\"{}\"", "x".repeat(weaver_trace::LOOP_ASK_LINE_BOUND));
    assert!(matches!(
        r.submit(event(
            Kind::LoopAsk,
            Some("t-1"),
            Some(loop_ask(Some("{}"), false, Some(&long), false)),
        )),
        Err(Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        })
    ));
    let next = r
        .submit(event(
            Kind::LoopAsk,
            Some("t-1"),
            Some(loop_ask(Some("{}"), false, None, true)),
        ))
        .expect("the digested form fits");
    assert_eq!(next, Sequence(2), "the refused line took no sequence");
}

/// A `state.write` payload: the key and the value's spelling, spliced.
fn state_write(key: &str, value: &str) -> Payload {
    Payload::StateWrite(weaver_trace::StateWrite {
        key: key.into(),
        value: raw_payload(value).unwrap(),
        origin: None,
        derived_from: Vec::new(),
    })
}

/// **`state.write` is turned, pairs with its own payload, and holds the value
/// as the loop spelled it**, per `weaver-trace-Spec` section 3: an object's
/// members in the order sent, the integers 2^64 - 1 and -2^63 exact, and the
/// escapes as they stand, byte for byte on the line.
///
/// Perturbations: drop `Kind::StateWrite` from `turn_required` and the
/// turnless write is admitted; drop its pairing row and the well-formed one
/// refuses; render the value through `serde_json::Value` instead of splicing
/// it and the members come out sorted.
#[test]
fn a_state_write_is_turned_and_splices_its_value() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let value = concat!(
        r#"{"zeta":18446744073709551615,"alpha":-9223372036854775808,"#,
        r#""mid":["a\"b\\c\n\u0001",null,true]}"#
    );
    r.submit(event(
        Kind::StateWrite,
        Some("t-1"),
        Some(state_write("plan", value)),
    ))
    .expect("a turned write within its bounds");
    let line = r
        .structure()
        .by_kind(Kind::StateWrite)
        .next()
        .unwrap()
        .line
        .to_string();
    assert!(line.contains("\"kind\":\"state.write\""), "{line}");
    assert!(
        line.contains(&format!(
            "\"payload\":{{\"key\":\"plan\",\"value\":{value}}}"
        )),
        "the value spliced byte for byte: {line}"
    );
    assert!(
        matches!(
            r.submit(event(
                Kind::StateWrite,
                None,
                Some(state_write("plan", "1"))
            )),
            Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::RequiredFieldAbsent { .. }
            })
        ),
        "a state.write outside a turn is refused"
    );
    assert!(
        r.submit(event(Kind::StateWrite, Some("t-1"), started()))
            .is_err(),
        "another kind's payload is refused"
    );
    assert!(
        r.submit(event(
            Kind::LoopAsk,
            Some("t-1"),
            Some(state_write("plan", "1"))
        ))
        .is_err(),
        "the payload under another kind is refused"
    );
}

/// **A `state.write` past its bounds is refused before it is sequenced**, per
/// `weaver-trace-Spec` section 3: a value of exactly
/// `STATE_WRITE_VALUE_BOUND` bytes of spelling is taken and one byte more is
/// refused, and a key of 255 bytes is taken while an empty key and a key of
/// 256 bytes are refused. The keys are counted in bytes: 128 two-byte
/// characters are 256 bytes.
///
/// Perturbations, each watched to fail: drop the value check, or set the
/// bound at 61441, and the long value is admitted; drop the empty-key check
/// and the empty key is admitted; drop the long-key check, or count the key
/// in characters, and the 256-byte key is admitted.
#[test]
fn a_state_write_past_its_bounds_is_refused_unsequenced() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    let spelled = |bytes: usize| format!("\"{}\"", "x".repeat(bytes - 2));
    assert_eq!(weaver_trace::STATE_WRITE_VALUE_BOUND, 61440);
    let at = r
        .submit(event(
            Kind::StateWrite,
            Some("t-1"),
            Some(state_write("k", &spelled(61440))),
        ))
        .expect("a value at the bound is taken");
    assert_eq!(at, Sequence(2));
    let key_255 = format!("{}a", "\u{e9}".repeat(127));
    assert_eq!(key_255.len(), 255);
    r.submit(event(
        Kind::StateWrite,
        Some("t-1"),
        Some(state_write(&key_255, "1")),
    ))
    .expect("a key of 255 bytes is taken");
    let key_256 = "\u{e9}".repeat(128);
    assert_eq!(key_256.len(), 256);
    for (key, value, what) in [
        ("k", spelled(61441), "a value one byte past the bound"),
        ("", "1".to_string(), "an empty key"),
        (key_256.as_str(), "1".to_string(), "a key of 256 bytes"),
    ] {
        assert!(
            matches!(
                r.submit(event(
                    Kind::StateWrite,
                    Some("t-1"),
                    Some(state_write(key, &value)),
                )),
                Err(Failure::RefusedOnSubmit {
                    reason: SubmitRefusal::PayloadMalformed
                })
            ),
            "{what} is refused"
        );
    }
    let next = r
        .submit(event(
            Kind::StateWrite,
            Some("t-1"),
            Some(state_write("k", "1")),
        ))
        .unwrap();
    assert_eq!(next, Sequence(4), "the refused writes took no sequence");
}

/// A recorder for the empty session and run, the worst case's identifiers.
fn empty_recorder() -> (Recorder, Scratch) {
    let (fd, path) = sink();
    let r = Recorder::receive(
        fd,
        RunRef(String::new()),
        SessionRef(String::new()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("receives");
    (r, path)
}

fn empty_event(kind: Kind, turn: Option<&str>, payload: Option<Payload>) -> Event {
    let mut event = event(kind, turn, payload);
    event.envelope.session = SessionRef(String::new());
    event.envelope.run = RunRef(String::new());
    event
}

/// An election that names nothing: no kind crosses but the floor's.
fn electing_nothing() -> weaver_trace::Election {
    weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    }
}

/// The worst `state.write`'s value and key, per `weaver-coordinator-loop-contract`
/// section 2.2's arithmetic: a value of exactly `STATE_WRITE_VALUE_BOUND`
/// bytes of spelling, and a key of 255 `U+0001` characters, each spelled
/// `\u0001` on the line, so the key's spelling is 1,532 bytes.
fn worst_write() -> (String, String) {
    let integer = "18446744073709551615,";
    let mut value = String::from("[");
    while value.len() + integer.len() + 4 <= weaver_trace::STATE_WRITE_VALUE_BOUND {
        value.push_str(integer);
    }
    let pad = weaver_trace::STATE_WRITE_VALUE_BOUND - value.len() - 3;
    value.push('"');
    value.push_str(&"x".repeat(pad));
    value.push_str("\"]");
    assert_eq!(value.len(), weaver_trace::STATE_WRITE_VALUE_BOUND);
    ("\u{1}".repeat(255), value)
}

/// **Whether a tee stands now** (`Recorder::tee_standing`, per
/// `weaver-coordinator-loop-contract` section 2.2): false with no tee attached,
/// true once one is, and false after the tee is lost, while `tee_lost` reads
/// false on the load that never stood one.
///
/// Perturbation: write `tee_standing` as `!tee_lost()` and the first
/// assertion fails, a load with no tee reading as one standing.
#[test]
fn a_tee_stands_only_while_one_is_attached_and_not_lost() {
    let (mut r, _path) = empty_recorder();
    assert!(!r.tee_standing(), "no tee attached");
    assert!(!r.tee_lost(), "nothing was lost");
    let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    r.attach_tee(weaver_trace::Tee::open(ours, String::new(), electing_nothing(), None).unwrap());
    assert!(r.tee_standing(), "a tee attached");
    drop(theirs);
    r.submit(empty_event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(empty_event(Kind::TurnStarted, Some(""), started()))
        .unwrap();
    r.submit(empty_event(
        Kind::StateWrite,
        Some(""),
        Some(state_write("k", "1")),
    ))
    .unwrap();
    assert!(!r.tee_standing(), "the closed peer lost the tee");
    assert!(r.tee_lost());
}

/// **The recorder names the first line the tee did not carry**
/// (`weaver-trace-Spec` section 3, `state.filtered`'s `tee_lost_at`): none
/// before a tee stands or while one does, then the sequence of the line whose
/// feed failed, which no later line moves.
///
/// Perturbations: name the next sequence, or the latest line's, and this
/// fails.
#[test]
fn a_lost_tee_names_the_first_line_it_did_not_carry() {
    let (mut r, _path) = empty_recorder();
    let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    let every_kind = weaver_trace::Election {
        all_kinds: true,
        ..electing_nothing()
    };
    r.attach_tee(weaver_trace::Tee::open(ours, String::new(), every_kind, None).unwrap());
    r.submit(empty_event(Kind::Load, None, Some(elections())))
        .unwrap();
    assert_eq!(r.tee_lost_at(), None, "the tee carried the load");
    drop(theirs);
    let first = r
        .submit(empty_event(Kind::TurnStarted, Some(""), started()))
        .unwrap();
    r.submit(empty_event(
        Kind::StateWrite,
        Some(""),
        Some(state_write("k", "1")),
    ))
    .unwrap();
    assert_eq!(first, weaver_trace::Sequence(1));
    assert_eq!(r.tee_lost_at(), Some(first));
    assert!(r.tee_lost());
}

/// **A lent tee carries the side run's lines and none of its lender's**, on
/// one stream with one opener (`weaver-coordinator-Spec` section 6.3, FK1),
/// and carries the lender's again once it is back. One that detached while it
/// was lent comes back as none, and the lender's next line is the first it did
/// not carry. A recorder that had no tee lends none, and none comes back as no
/// loss.
///
/// Perturbations: lend a clone and keep the tee; open a second one; take none
/// back as nothing lost; mark a loss where nothing was lent.
#[test]
fn a_lent_tee_carries_one_record_at_a_time() {
    use std::io::Read;
    let every_kind = || weaver_trace::Election {
        all_kinds: true,
        ..electing_nothing()
    };
    let load = |r: &mut Recorder| {
        r.submit(empty_event(Kind::Load, None, Some(elections())))
            .unwrap()
    };
    let turn = |r: &mut Recorder| {
        r.submit(empty_event(Kind::TurnStarted, Some(""), started()))
            .unwrap()
    };
    let (mut real, _real_path) = empty_recorder();
    let (mut side, _side_path) = empty_recorder();
    let (ours, mut theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    theirs.set_nonblocking(true).unwrap();
    let mut came = || {
        let mut text = String::new();
        let _ = theirs.read_to_string(&mut text);
        text.lines().count()
    };
    real.attach_tee(weaver_trace::Tee::open(ours, String::new(), every_kind(), None).unwrap());
    load(&mut real);
    let opener = came() - 1;

    side.attach_tee(real.lend_tee().expect("a tee stands"));
    assert!(!real.tee_standing());
    assert_eq!(came(), 0, "a lent tee opens no second time");
    turn(&mut real);
    assert_eq!(came(), 0, "the lender's line does not cross");
    assert!(!real.tee_lost(), "lent is not lost");
    load(&mut side);
    assert_eq!(came(), 1);

    real.take_tee_back(side.lend_tee());
    assert!(real.tee_standing());
    turn(&mut side);
    assert_eq!(came(), 0, "the side run's line does not cross any more");
    real.submit(empty_event(
        Kind::StateWrite,
        Some(""),
        Some(state_write("k", "1")),
    ))
    .unwrap();
    assert_eq!(came(), 1);
    assert!(opener <= 1, "one opener at most");

    side.attach_tee(real.lend_tee().expect("it stands again"));
    drop(theirs);
    side.submit(empty_event(
        Kind::StateWrite,
        Some(""),
        Some(state_write("k", "1")),
    ))
    .unwrap();
    assert!(side.tee_lost());
    real.take_tee_back(side.lend_tee());
    let next = real
        .submit(empty_event(
            Kind::StateWrite,
            Some(""),
            Some(state_write("k", "2")),
        ))
        .unwrap();
    assert_eq!(real.tee_lost_at(), Some(next));

    let (mut bare, _bare_path) = empty_recorder();
    assert!(bare.lend_tee().is_none());
    bare.take_tee_back(None);
    assert!(!bare.tee_lost(), "nothing was lent");
}

/// **The worst `state.write` distills to 63,100 bytes and crosses an undrained
/// socket whole**, per `weaver-coordinator-loop-contract` section 2.2 and
/// `weaver-trace-Spec` section 3: the bound keeps the distillate under a third
/// of the tee socket's default send buffer, 212,992 bytes. Measured on the
/// worst inputs (the value at the bound, the key of 255 `U+0001`, the
/// envelope's identifiers empty and the sequence at 2^64 - 1), the distillate
/// is 63,100 bytes with its newline. On a nonblocking `AF_UNIX` stream pair
/// whose peer reads nothing, the tee takes the first such write whole, and the
/// peer reads that distillate whole after the opener. Where the host's default
/// send buffer is the 212,992 bytes the arithmetic names, the tee takes three
/// writes whole and a burst past the buffer loses it, which the recorder
/// reports: the loop contract states that burst as a limit. A host whose
/// default differs prints a SKIP line for the burst alone, since the count is
/// the buffer's and not the code's.
///
/// Perturbations: raise the bound to 61441 and the worst value grows a byte
/// with it, so the distillate measures 63,101 bytes and the length assertion
/// fails; drop the floor, or read the election before it, and the election
/// naming nothing distills no write, so the floor's `expect` fails.
#[test]
fn the_worst_state_write_crosses_an_undrained_tee_whole() {
    let (key, value) = worst_write();
    let (mut r, _path) = empty_recorder();
    let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    let opener = weaver_trace::opener("", &electing_nothing(), None);
    r.attach_tee(weaver_trace::Tee::open(ours, String::new(), electing_nothing(), None).unwrap());
    r.submit(empty_event(Kind::Load, None, Some(elections())))
        .unwrap();
    r.submit(empty_event(Kind::TurnStarted, Some(""), started()))
        .unwrap();
    r.submit(empty_event(
        Kind::StateWrite,
        Some(""),
        Some(state_write(&key, &value)),
    ))
    .expect("the worst write is within the bounds");
    assert!(r.tee_standing(), "the first write was taken whole");
    let line = r
        .structure()
        .by_kind(Kind::StateWrite)
        .next()
        .unwrap()
        .line
        .to_string();
    let worst_line = line.replace(
        "\"sequence\":\"2\"",
        "\"sequence\":\"18446744073709551615\"",
    );
    assert_ne!(worst_line, line, "the sequence was rewritten to its worst");
    let worst =
        weaver_trace::distill(&worst_line, &electing_nothing()).expect("the floor carries it");
    assert_eq!(
        worst.len(),
        63_100,
        "the worst distillate, newline included"
    );
    assert!(
        worst.len() * 3 < 212_992,
        "under a third of the default buffer"
    );
    let frame = weaver_trace::distill(&line, &electing_nothing()).unwrap();

    let default = std::fs::read_to_string("/proc/sys/net/core/wmem_default")
        .ok()
        .and_then(|read| read.trim().parse::<usize>().ok());
    let mut whole = 1;
    while r.tee_standing() && whole < 10 {
        r.submit(empty_event(
            Kind::StateWrite,
            Some(""),
            Some(state_write(&key, &value)),
        ))
        .unwrap();
        if r.tee_standing() {
            whole += 1;
        }
    }
    if default == Some(212_992) {
        assert!(whole >= 3, "three worst writes cross whole, {whole} did");
        assert!(
            !r.tee_standing() && r.tee_lost(),
            "a burst past the buffer loses the tee, and the recorder says so"
        );
    } else {
        eprintln!("SKIP the burst: the host's default send buffer reads {default:?}, not 212992");
    }

    use std::io::Read;
    theirs.set_nonblocking(true).unwrap();
    let mut held = Vec::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        match (&theirs).read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => held.extend_from_slice(&buffer[..n]),
            Err(_) => break,
        }
    }
    assert!(held.starts_with(opener.as_bytes()), "the opener first");
    let first = &held[opener.len()..opener.len() + frame.len()];
    assert_eq!(first, frame.as_bytes(), "the first distillate whole");
}

/// **A `Seeding` run's recorder admits a turnless `state.write`, and every
/// other recorder refuses one** (`weaver-trace-Spec` sections 3 and 5, the
/// operator's ruling of 2026-12-10): the harness receives the run's recorder
/// with `TurnlessWrites::Admitted` under the `Seeding` binding alone, and the
/// turn rule reads that and nothing in the event. The exception is the write's
/// alone: a turnless `loop.ask` still refuses under `Admitted`.
///
/// Perturbations: drop the exception from `admit`, and the admitted write
/// refuses; make it ignore `turnless_writes`, and the refused recorder admits
/// the write; widen it past `Kind::StateWrite`, and the turnless `loop.ask`
/// is admitted.
#[test]
fn a_turnless_state_write_is_admitted_in_a_seeding_run_alone() {
    let (fd, _path) = sink();
    let mut seeding = Recorder::receive(
        fd,
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Admitted,
    )
    .expect("receives");
    seeding
        .submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    seeding
        .submit(event(
            Kind::StateWrite,
            None,
            Some(state_write("approved-verbs", r#"{"verbs":["add"]}"#)),
        ))
        .expect("a seeded write stands with no turn");
    let line = seeding
        .structure()
        .by_kind(Kind::StateWrite)
        .next()
        .unwrap()
        .line
        .to_string();
    assert!(
        !line.contains("\"turn\""),
        "the write names no turn: {line}"
    );
    assert!(
        matches!(
            seeding.submit(event(
                Kind::LoopAsk,
                None,
                Some(loop_ask(Some("{}"), false, None, true)),
            )),
            Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::RequiredFieldAbsent { .. }
            })
        ),
        "the exception is the write's alone"
    );

    let (mut serving, _path) = recorder();
    serving
        .submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    assert!(
        matches!(
            serving.submit(event(Kind::StateWrite, None, Some(state_write("k", "1")))),
            Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::RequiredFieldAbsent { .. }
            })
        ),
        "a recorder received with turnless writes refused refuses one"
    );
}

/// An `admin.act` payload, spliced: a record whose `command` is padded so the
/// payload's spelling is `bytes` long.
fn admin_act(bytes: usize) -> Payload {
    let base = r#"{"act":"0123456789abcdef","verb":"load","command":"","uid":0,"answer":"loaded","started_wall_ms":1,"ended_wall_ms":2,"started_monotonic_ns":"3","ended_monotonic_ns":"4","boot":"0123abcd-4567-89ab-cdef-0123456789ab"}"#;
    let padded = base.replacen(
        r#""command":"""#,
        &format!(r#""command":"{}""#, "x".repeat(bytes - base.len())),
        1,
    );
    assert_eq!(padded.len(), bytes);
    Payload::AdminAct(serde_json::value::RawValue::from_string(padded).unwrap())
}

/// **An `admin.act` is turnless, carries its record, and holds within its
/// bound**, per `weaver-trace-Spec` section 3: a record of exactly
/// `ADMIN_ACT_BOUND` bytes is taken directly after `load`, one byte more is
/// refused, a turned one is refused, one without a payload or under another
/// payload is refused, and no refusal takes a sequence.
///
/// Perturbations, each watched to fail: drop the bound check, or set the
/// bound at 4097, and the long record is admitted; drop `AdminAct` from
/// `turn_forbidden` and the turned record is admitted; drop its pairing row
/// and the record at the bound is refused.
#[test]
fn an_admin_act_is_turnless_and_bounded() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    assert_eq!(weaver_trace::ADMIN_ACT_BOUND, 4096);
    let at = r
        .submit(event(Kind::AdminAct, None, Some(admin_act(4096))))
        .expect("a record at the bound is taken");
    assert_eq!(at, Sequence(1));
    for (turn, payload, what) in [
        (
            None,
            Some(admin_act(4097)),
            "a record one byte past the bound",
        ),
        (Some("t-1"), Some(admin_act(300)), "a turned record"),
        (None, None, "a record with no payload"),
        (None, started(), "another kind's payload"),
    ] {
        assert!(
            matches!(
                r.submit(event(Kind::AdminAct, turn, payload)),
                Err(Failure::RefusedOnSubmit { .. })
            ),
            "{what} is refused"
        );
    }
    let next = r
        .submit(event(Kind::AdminAct, None, Some(admin_act(300))))
        .unwrap();
    assert_eq!(next, Sequence(2), "the refused records took no sequence");
}

/// **`model.context` is turn-optional and renders its members in order**
/// (the adapter scale amendment, SCL-4): the load's context is written right
/// after `load` with its scale and adapter alone, and a context a generation
/// makes falls inside its turn with the prefix and the placement records
/// too. The placement is the SPU's account, spliced.
///
/// Perturbations: drop `Kind::ModelContext` from the turn-optional set and
/// one of the two submissions refuses; drop the `skip_serializing_if` on
/// `prefix` and the load's line carries a `null` it must not.
#[test]
fn a_model_context_is_turn_optional_and_renders_its_members() {
    let (mut r, _path) = recorder();
    r.submit(event(Kind::Load, None, Some(elections())))
        .unwrap();
    let adapter = || {
        Some(weaver_trace::ContextAdapter {
            artifact: "/models/adapter.gguf".into(),
            sha256: "a".repeat(64),
        })
    };
    r.submit(event(
        Kind::ModelContext,
        None,
        Some(Payload::ModelContext(weaver_trace::ModelContext {
            scale: Some(1.0),
            adapter: adapter(),
            prefix: None,
            placement: None,
        })),
    ))
    .expect("the load's context is turnless");
    r.submit(event(Kind::TurnStarted, Some("t-1"), started()))
        .unwrap();
    r.submit(event(
        Kind::ModelContext,
        Some("t-1"),
        Some(Payload::ModelContext(weaver_trace::ModelContext {
            scale: Some(0.5),
            adapter: adapter(),
            prefix: Some(vec![7, 8, 9]),
            placement: Some(
                weaver_trace::raw_payload(r#"["llama_context: n_ctx = 512"]"#).unwrap(),
            ),
        })),
    ))
    .expect("a context a generation makes carries its turn");
    let lines: Vec<String> = r
        .structure()
        .by_kind(Kind::ModelContext)
        .map(|record| record.line.to_string())
        .collect();
    assert_eq!(lines.len(), 2);
    let sha = "a".repeat(64);
    assert!(
        lines[0].contains(&format!(
            "\"payload\":{{\"scale\":1.0,\"adapter\":{{\"artifact\":\"/models/adapter.gguf\",\"sha256\":\"{sha}\"}}}}"
        )),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(&format!(
            "\"payload\":{{\"scale\":0.5,\"adapter\":{{\"artifact\":\"/models/adapter.gguf\",\"sha256\":\"{sha}\"}},\"prefix\":[7,8,9],\"placement\":[\"llama_context: n_ctx = 512\"]}}"
        )),
        "{}",
        lines[1]
    );
    assert!(lines[1].contains("\"turn\":\"t-1\""), "{}", lines[1]);
}
