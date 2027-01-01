//! The pass-behavior watches of `weaver-diagnostic-Spec` section 7,
//! bought by the loop act: the seat is granted against a scripted
//! custodian and a scripted decode peer, and the record on disk is what
//! each watch reads.

use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;

use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};

use crate::authorship::Author;
use crate::engine::Ports;
use crate::record::Record;
use weaver_types::SessionId;

/// `answer` as a member sends it to `ask`: under the ask's number where the
/// ask carries one as its last member. `behind` says its number in its body.
pub(crate) fn numbered(ask: &str, answer: &str) -> String {
    use weaver_types::ask_ordinal::{split_ordinal, with_ordinal};
    match split_ordinal(ask) {
        Some((ordinal, _)) if !ask.starts_with(r#"{"ask":"behind""#) => {
            with_ordinal(answer, ordinal).trim_end().to_string()
        }
        _ => answer.to_string(),
    }
}

fn sink() -> (OwnedFd, crate::scratch::Scratch) {
    let path = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-replay-{}-{:?}.ndjson",
        std::process::id(),
        std::thread::current().id()
    )));
    let file = crate::scratch::exclusive_file(&path);
    (OwnedFd::from(file), path)
}

fn diagnostic_record(sink: OwnedFd, session: &str) -> Record {
    Record::from(
        weaver_diagnostic::Recorder::receive(
            sink,
            weaver_diagnostic::RunRef("r-d".into()),
            weaver_diagnostic::SessionRef(session.into()),
        )
        .expect("the recorder receives"),
    )
}

fn listener() -> (
    crate::channel::CoordinationListener,
    crate::scratch::Scratch,
) {
    let dir = crate::scratch::dir(format!(
        "weaver-replay-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let listener = crate::channel::bind_coordination(&dir.join("c.sock")).expect("bind");
    (listener, dir)
}

fn record_lines(path: &std::path::Path) -> Vec<serde_json::Value> {
    let mut text = String::new();
    std::fs::File::open(path)
        .expect("the record reopens")
        .read_to_string(&mut text)
        .expect("the record reads");
    text.lines()
        .map(|line| serde_json::from_str(line).expect("a record line parses"))
        .collect()
}

/// One valid recorded generation, as the custodian would answer it.
fn sealed_answer() -> String {
    concat!(
        r#"{"answer":{"replay":{"events":["#,
        r#"{"envelope":{"kind":"model.request","run":"r-1","turn":"t-1","sequence":"4"},"#,
        r#""pairs":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}},"#,
        r#"{"envelope":{"kind":"model.measurement","run":"r-1","turn":"t-1","sequence":"6"},"#,
        r#""pairs":{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}"#,
        r#"]}}}"#,
        "\n"
    )
    .to_string()
}

/// A drive against scripted peers: the custodian's answer (or a closed
/// door), the decode peer's script, and the record read back.
fn run_drive(
    custodian: Option<String>,
    decode_script: fn(std::os::fd::OwnedFd),
) -> (Result<(), crate::engine::TurnError>, Vec<serde_json::Value>) {
    run_drive_as(custodian, decode_script, "s-d")
}

fn run_drive_as(
    custodian: Option<String>,
    decode_script: fn(std::os::fd::OwnedFd),
    destination: &str,
) -> (Result<(), crate::engine::TurnError>, Vec<serde_json::Value>) {
    run_drive_at(custodian, decode_script, destination, None)
}

/// A drive under an elected field of `field_depth`, where one stands.
fn run_drive_at(
    custodian: Option<String>,
    decode_script: fn(std::os::fd::OwnedFd),
    destination: &str,
    field_depth: Option<u32>,
) -> (Result<(), crate::engine::TurnError>, Vec<serde_json::Value>) {
    let (sink_fd, path) = sink();
    let mut record = diagnostic_record(sink_fd, destination);
    let session = SessionId(destination.into());
    let author = Author::new(&session, &weaver_types::RunId("r-d".into()));

    let (ours, theirs) = UnixStream::pair().expect("state pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut state = crate::state::StateSeam::new(ours);
    let state_peer = std::thread::spawn(move || {
        let mut peer = theirs;
        let mut taken = [0u8; 256];
        let Some(answer) = custodian else {
            let _ = peer.read(&mut taken);
            return;
        };
        let n = peer.read(&mut taken).expect("reads the ask");
        let ask = std::str::from_utf8(&taken[..n]).expect("an ask is text");
        let answer = numbered(ask.trim_end(), answer.trim_end());
        peer.write_all(format!("{answer}\n").as_bytes())
            .expect("answers");
        // Held open until the drive finishes with it.
        let _ = peer.read(&mut taken);
    });

    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("decode pair");
    let decode = crate::channel::decode_from_owned(near);
    let decode_peer = std::thread::spawn(move || decode_script(far));

    let (coordination, _coordination_dir) = listener();
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let outcome = {
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut record,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &coordination,
            None,
            None,
            Some(&mut state),
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        super::drive(&mut ports, false, "art", field_depth)
    };
    drop(decode);
    drop(state);
    decode_peer.join().expect("the decode peer finishes");
    state_peer.join().expect("the custodian finishes");
    let lines = record_lines(&path);
    std::fs::remove_file(&path).ok();
    (outcome, lines)
}

fn idle_decode(_far: std::os::fd::OwnedFd) {}

/// **The record identifies itself at the open, and an absent answer
/// invents nothing.** The custodian's door closes without answering,
/// and the record holds exactly the bracket: `replay.opened` first, no
/// `replay.identity` filled from defaults, and the close carrying the
/// abandoned outcome with the ask-unanswered reason.
///
/// Perturbation: drop the opened authoring from the drive and the
/// first-event assertion fails, the record opening with its close.
/// Watched under exactly that removal.
///
/// conforms: diagnostic-record-identifies-itself-at-the-open
/// conforms: diagnostic-identity-absent-not-invented
#[test]
fn an_absent_answer_abandons_and_the_record_opens_with_the_opened_kind() {
    let (outcome, lines) = run_drive(None, idle_decode);
    assert!(outcome.is_ok(), "an abandoned pass is not a fault");
    assert_eq!(
        lines[0]["kind"], "replay.opened",
        "the bracket opens with the opening kind"
    );
    assert!(
        lines.iter().all(|l| l["kind"] != "replay.identity"),
        "no identity is invented from an answer that never arrived"
    );
    let close = lines.last().expect("the close stands");
    assert_eq!(close["kind"], "replay.closed");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned");
    assert_eq!(
        close["payload"]["outcome"]["reason"]["kind"],
        "replay_ask_unanswered"
    );
}

/// **Refused holdings author no identity either**, the case that bites:
/// a refused reading has everything an identity event would carry and
/// must still author nothing. The custodian answers a measurement with
/// no preceding request, the grouping refuses, and the close names it.
///
/// Perturbation: author a default-filled identity on the refusal path
/// and this fails, the refused pass carrying an identity it never
/// established. Watched under exactly that addition.
///
/// conforms: diagnostic-identity-absent-not-invented
#[test]
fn refused_holdings_author_no_identity() {
    let unpaired = concat!(
        r#"{"answer":{"replay":{"events":["#,
        r#"{"envelope":{"kind":"model.measurement","run":"r-1","turn":"t-1","sequence":"6"},"#,
        r#""pairs":{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}"#,
        r#"]}}}"#,
        "\n"
    )
    .to_string();
    let (outcome, lines) = run_drive(Some(unpaired), idle_decode);
    assert!(outcome.is_ok());
    assert!(
        lines.iter().all(|l| l["kind"] != "replay.identity"),
        "a pass that refused its holdings authors none of these"
    );
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned");
    assert_eq!(
        close["payload"]["outcome"]["reason"]["kind"],
        "identity_refused"
    );
    assert!(
        close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("t-1")),
        "the refusal names the turn: {close}"
    );
}

/// One recorded generation whose `sampling` block is `block`, as the
/// custodian would answer it.
fn answer_with_sampling(block: &str) -> String {
    format!(
        concat!(
            r#"{{"answer":{{"replay":{{"events":["#,
            r#"{{"envelope":{{"kind":"model.request","run":"r-1","turn":"t-1","sequence":"4"}},"#,
            r#""pairs":{{"rendered":"hi","template":"tmpl","sampling":{}}}}},"#,
            r#"{{"envelope":{{"kind":"model.measurement","run":"r-1","turn":"t-1","sequence":"6"}},"#,
            r#""pairs":{{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}}}"#,
            r#"]}}}}}}"#,
            "\n"
        ),
        block
    )
}

/// A recorded set no default of this crate holds, member for member.
const RECORDED: &str = r#"{"temperature":0.5,"top_k":7,"top_p":0.9,"repetition_penalty":1.3,"repetition_window":16,"seed":37,"generation_seed":5}"#;

/// **Each re-feed carries the six members its recorded generation ran
/// under, and the input identifiers its measurement recorded**, per `diagnostic-replay-loop` section 2 and
/// `weaver-coordinator-Spec` section 6.1: the stand-in reads the directive's
/// `sampling` and requires the recorded block less `generation_seed`, which
/// is the SPU's own record of the draw. The recorded values differ from the
/// seat's carried set in every member, so a re-feed sent with any other set
/// fails here.
///
/// Perturbation: pass `crate::engine::test_carried().sampling`, or any fixed
/// set, to `seat.refeed` in `drive` in place of `source.carried`, or an empty
/// list in place of `source.input_tokens`, and the stand-in's assertion fails.
#[test]
fn a_refeed_carries_the_recorded_values() {
    fn checks_the_carried_set(far: std::os::fd::OwnedFd) {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
        let directive: serde_json::Value =
            serde_json::from_slice(&buf[..n]).expect("the directive parses");
        assert_eq!(
            directive["kind"], "re_feed",
            "the drive crossed: {directive}"
        );
        assert_eq!(
            directive["sampling"],
            serde_json::json!({
                "temperature": 0.5,
                "top_k": 7,
                "top_p": 0.9,
                "repetition_penalty": 1.3,
                "repetition_window": 16,
                "seed": 37,
            }),
            "the re-feed carries the recorded six: {directive}"
        );
        assert_eq!(directive["rendered"], "hi");
        assert_eq!(directive["input_tokens"], serde_json::json!([1, 2]));
        assert_eq!(directive["path"], serde_json::json!([3]));
        let refed = format!(
            concat!(
                r#"{{"kind":"re_fed","body":{{"emission":"hi","finish":"completed","#,
                r#""content":[{{"type":"text","text":"hi"}}],"#,
                r#""request":{{"rendered":"hi","template":"tmpl","sampling":{}}},"#,
                r#""measurement":{{"input_tokens":[1,2],"output_tokens":[3],"#,
                r#""model":"art","weights_hash":"h"}},"#,
                r#""resident":6,"capacity":64,"scale":null}}}}"#
            ),
            RECORDED
        );
        send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
    }
    let (outcome, lines) = run_drive(Some(answer_with_sampling(RECORDED)), checks_the_carried_set);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(
        close["payload"]["outcome"]["kind"], "certified",
        "the recorded set re-fed certifies: {close}"
    );
}

/// **A recorded block missing a member fails input identity**, before any
/// re-feed, naming the turn and the member, per `diagnostic-replay-loop`
/// section 3, step 1: a default in its place would re-feed under a value
/// the source never ran with. A block holding the six and more reads, the
/// `generation_seed` beside them being the SPU's own record.
///
/// Perturbation: default a missing member in `carried_members` and the
/// pass reaches the re-feed, which the idle stand-in never answers.
#[test]
fn a_recorded_block_missing_a_member_refuses_at_identity() {
    for (member, block) in [
        (
            "temperature",
            r#"{"top_k":7,"top_p":0.9,"repetition_penalty":1.3,"repetition_window":16,"seed":37}"#,
        ),
        (
            "top_k",
            r#"{"temperature":0.5,"top_p":0.9,"repetition_penalty":1.3,"repetition_window":16,"seed":37}"#,
        ),
        (
            "top_p",
            r#"{"temperature":0.5,"top_k":7,"repetition_penalty":1.3,"repetition_window":16,"seed":37}"#,
        ),
        (
            "repetition_penalty",
            r#"{"temperature":0.5,"top_k":7,"top_p":0.9,"repetition_window":16,"seed":37}"#,
        ),
        (
            "repetition_window",
            r#"{"temperature":0.5,"top_k":7,"top_p":0.9,"repetition_penalty":1.3,"seed":37}"#,
        ),
        (
            "seed",
            r#"{"temperature":0.5,"top_k":7,"top_p":0.9,"repetition_penalty":1.3,"repetition_window":16}"#,
        ),
    ] {
        let (outcome, lines) = run_drive(Some(answer_with_sampling(block)), idle_decode);
        assert!(outcome.is_ok(), "{member}");
        assert!(
            lines.iter().all(|l| l["kind"] != "replay.identity"),
            "without {member} no identity is authored"
        );
        let close = lines.last().expect("the close stands");
        assert_eq!(
            close["payload"]["outcome"]["reason"]["kind"], "identity_refused",
            "without {member}: {close}"
        );
        let detail = close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .unwrap_or_default();
        assert!(
            detail.contains("t-1") && detail.contains(member),
            "the refusal names the turn and {member}: {detail}"
        );
    }
}

/// **A recorded `top_k` the elected field cannot report past fails input
/// identity**, before any re-feed, naming both numbers, per
/// `diagnostic-replay-loop` section 3, step 1 and `weaver-spu-Spec` section
/// 7.5: every re-feed of that generation would refuse as `FieldBelowCutoff`.
/// Zero refuses too, its cutoff being the whole vocabulary. The control, a
/// depth at the recorded `top_k`, certifies.
///
/// Perturbation: drop the depth check from `drive` and both refusing cases
/// reach the re-feed, which the idle stand-in never answers.
#[test]
fn a_recorded_top_k_past_the_field_depth_refuses_at_identity() {
    let zero = RECORDED.replace(r#""top_k":7"#, r#""top_k":0"#);
    for (label, block, depth) in [("above", RECORDED.to_string(), 6), ("zero", zero, 64)] {
        let (outcome, lines) = run_drive_at(
            Some(answer_with_sampling(&block)),
            idle_decode,
            "s-d",
            Some(depth),
        );
        assert!(outcome.is_ok(), "{label}");
        let close = lines.last().expect("the close stands");
        assert_eq!(
            close["payload"]["outcome"]["reason"]["kind"], "identity_refused",
            "{label}: {close}"
        );
        let detail = close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .unwrap_or_default();
        let top_k = if label == "zero" {
            "top_k 0"
        } else {
            "top_k 7"
        };
        assert!(
            detail.contains(top_k) && detail.contains(&format!("depth {depth}")),
            "{label}: the refusal names both numbers: {detail}"
        );
    }
    fn answers_the_recorded(far: std::os::fd::OwnedFd) {
        let mut buf = vec![0u8; 65536];
        let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
        let refed = format!(
            concat!(
                r#"{{"kind":"re_fed","body":{{"emission":"hi","finish":"completed","#,
                r#""content":[{{"type":"text","text":"hi"}}],"#,
                r#""request":{{"rendered":"hi","template":"tmpl","sampling":{}}},"#,
                r#""measurement":{{"input_tokens":[1,2],"output_tokens":[3],"#,
                r#""model":"art","weights_hash":"h"}},"#,
                r#""resident":6,"capacity":64,"scale":null}}}}"#
            ),
            RECORDED
        );
        send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
    }
    let (outcome, lines) = run_drive_at(
        Some(answer_with_sampling(RECORDED)),
        answers_the_recorded,
        "s-d",
        Some(7),
    );
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(
        close["payload"]["outcome"]["kind"], "certified",
        "a depth at the recorded top_k certifies: {close}"
    );
}

/// **A pass that died manufactures no outcome.** The decode peer takes
/// the re-feed directive and closes, the drive loses the channel, and
/// the record ends where the replay stopped: the bracket closed
/// stopped, and no `replay.closed` at all - the fourth outcome is the
/// absence of the event.
///
/// Perturbation: author a `replay.closed` on the channel-lost arm and
/// this fails, a death path carrying an outcome. Watched under exactly
/// that addition.
///
/// conforms: diagnostic-outcome-absent-not-manufactured
#[test]
fn a_dead_seam_mid_replay_manufactures_no_outcome() {
    fn takes_and_closes(far: std::os::fd::OwnedFd) {
        let mut buf = vec![0u8; 65536];
        let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
        drop(far);
    }
    let (outcome, lines) = run_drive(Some(sealed_answer()), takes_and_closes);
    assert!(
        matches!(outcome, Err(crate::engine::TurnError::ChannelLost)),
        "the loss surfaces to end service"
    );
    assert!(
        lines.iter().any(|l| l["kind"] == "replay.identity"),
        "the identity had been established before the death"
    );
    assert!(
        lines.iter().all(|l| l["kind"] != "replay.closed"),
        "a death path authors no outcome: the absence is the fourth outcome"
    );
    let close = lines.last().expect("the bracket still closed");
    assert_eq!(
        close["kind"], "turn.closed",
        "the turn bracket closed stopped"
    );
    assert_eq!(close["payload"]["close"], "stopped");
}

fn answers_refed(far: std::os::fd::OwnedFd) {
    let mut buf = vec![0u8; 65536];
    let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
    let directive: serde_json::Value =
        serde_json::from_slice(&buf[..n]).expect("the directive parses");
    assert_eq!(
        directive["kind"], "re_feed",
        "the drive crossed: {directive}"
    );
    let refed = concat!(
        r#"{"kind":"re_fed","body":{"emission":"hi","finish":"completed","#,
        r#""content":[{"type":"text","text":"hi"}],"#,
        r#""request":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}},"#,
        r#""measurement":{"input_tokens":[1,2],"output_tokens":[3],"#,
        r#""model":"art","weights_hash":"h"},"#,
        r#""resident":6,"capacity":64,"scale":null}}"#
    );
    send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
}

/// **A generation that drew nothing certifies by its input** (section 2): its
/// empty path crosses as it was recorded, and an input that differs is still a
/// divergence. That no column crosses is the SPU's, watched there.
///
/// Perturbation: refuse an empty output in `measurement_members`, and both
/// cases are abandoned.
#[test]
fn a_generation_that_drew_nothing_certifies() {
    fn answers(far: std::os::fd::OwnedFd, input: &str) {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
        let asked: serde_json::Value = serde_json::from_slice(&buf[..n]).expect("parses");
        assert_eq!(asked["kind"], "re_feed", "{asked}");
        assert_eq!(asked["path"], serde_json::json!([]), "{asked}");
        let refed = concat!(
            r#"{"kind":"re_fed","body":{"emission":"","finish":"completed","content":[],"#,
            r#""request":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}},"#,
            r#""measurement":{"input_tokens":INPUT,"output_tokens":[],"model":"art","weights_hash":"h"},"#,
            r#""resident":5,"capacity":64,"scale":null}}"#
        )
        .replace("INPUT", input);
        send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
    }
    let source = generation("t-1", 4, 6).replace(r#""output_tokens":[3]"#, r#""output_tokens":[]"#);
    assert!(source.contains(r#""output_tokens":[]"#), "{source}");
    let source = [source];
    let (outcome, _) = closed_over(&source, |far| answers(far, "[1,2]"));
    assert_eq!(outcome["kind"], "certified", "{outcome}");
    let (outcome, _) = closed_over(&source, |far| answers(far, "[1,7]"));
    assert_eq!(outcome["kind"], "diverged", "{outcome}");
}

/// **A matching replay certifies, the bracket mirrored whole, under
/// the run's own session.** The decode peer answers the re-feed with
/// the recorded path recomputed, the pass closes certified, and the
/// identity payload names the replayed session by the one name the
/// contract gives it. The envelope's session needs no watch here: the
/// writer binds it by construction at submit, the crossing
/// unrepresentable, and that crate's own record carries the claim -
/// this test's per-line read is the loop confirming what construction
/// already holds.
///
/// Perturbation: fill `replayed_session` from anything but the
/// declared session's name in the drive and the identity assertion
/// fails. Watched under exactly that change.
#[test]
fn a_matching_replay_certifies_under_the_runs_own_session() {
    let (outcome, lines) = run_drive(Some(sealed_answer()), answers_refed);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["kind"], "replay.closed");
    assert_eq!(
        close["payload"]["outcome"]["kind"], "certified",
        "the matching path certifies: {close}"
    );
    for line in &lines {
        assert_eq!(
            line["session"], "s-d",
            "every envelope is the run's own session: {line}"
        );
    }
    let identity = lines
        .iter()
        .find(|l| l["kind"] == "replay.identity")
        .expect("the identity stands");
    assert_eq!(
        identity["payload"]["replayed_session"], "s-d",
        "and the identity names the replayed session"
    );
    let kinds: Vec<&str> = lines.iter().filter_map(|l| l["kind"].as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "replay.opened",
            "recall",
            "replay.identity",
            "turn.started",
            "model.request",
            "model.output",
            "model.measurement",
            "message.assistant",
            "turn.closed",
            "replay.closed",
        ],
        "the certified pass authors the mirrored bracket whole"
    );
    // The replay ask is recorded by the seat that made it, inside the
    // bracket and ahead of the identity the loop establishes from it,
    // named by the answer's bounds and count.
    let recall = lines
        .iter()
        .find(|l| l["kind"] == "recall")
        .expect("the replay ask is recorded");
    assert_eq!(recall["payload"]["ask"]["verb"], "replay");
    assert_eq!(
        recall["payload"]["count"], 2,
        "the events the member answered"
    );
    assert_eq!(
        recall["payload"]["returned"],
        serde_json::json!([
            {"run": "r-1", "turn": "t-1", "sequence": "4", "kind": "model.request"},
            {"run": "r-1", "turn": "t-1", "sequence": "6", "kind": "model.measurement"}
        ]),
        "named by its first and last events: {recall}"
    );
}

/// E1: the destination names the seat, holdings, and diagnostic identity;
/// the unchanged operator-held record identifies the source. Its digest
/// belongs to the analysis artifact, not a field invented by this loop.
/// Perturbation: replace `seat.session_name()` with the source name; the
/// identity assertions fail although the recomputed token path matches.
#[test]
fn a_diagnostic_destination_certifies_without_renaming_source_evidence() {
    const SOURCE: &str = concat!(
        r#"{"session":"s-source","run":"r-source","turn":"t-1","sequence":"4","kind":"model.request","payload":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}}"#,
        "\n",
        r#"{"session":"s-source","run":"r-source","turn":"t-1","sequence":"6","kind":"model.measurement","payload":{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}"#,
        "\n",
    );
    let source: Vec<serde_json::Value> = SOURCE
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let source_before = source.clone();
    // Exercise two destinations so the seat's name cannot be replaced
    // by a fixed diagnostic spelling that happens to fit one fixture.
    for destination in ["s-diagnostic-one", "s-diagnostic-two"] {
        assert_ne!(destination, source[0]["session"].as_str().unwrap());
        let events: Vec<serde_json::Value> = source
            .iter()
            .map(|event| {
                serde_json::json!({
                    "envelope": {
                        "session": destination,
                        "run": event["run"], "turn": event["turn"],
                        "sequence": event["sequence"], "kind": event["kind"],
                    },
                    "pairs": event["payload"],
                })
            })
            .collect();
        for (held, original) in events.iter().zip(&source) {
            assert_eq!(held["envelope"]["session"], destination);
            for field in ["run", "turn", "sequence", "kind"] {
                assert_eq!(held["envelope"][field], original[field]);
            }
            assert_eq!(held["pairs"], original["payload"]);
        }
        let answer = format!(
            "{}\n",
            serde_json::json!({"answer":{"replay":{"events":events}}})
        );
        let (outcome, lines) = run_drive_as(Some(answer), answers_refed, destination);
        assert!(outcome.is_ok());
        let close = lines.last().expect("the pass closes");
        assert_eq!(close["kind"], "replay.closed");
        assert_eq!(close["payload"]["outcome"]["kind"], "certified");
        assert!(lines.iter().all(|line| line["session"] == destination));
        let identity = lines
            .iter()
            .find(|line| line["kind"] == "replay.identity")
            .expect("the input identity was established");
        assert_eq!(identity["payload"]["replayed_session"], destination);
        assert_eq!(identity["payload"]["model"], "art");
        assert_eq!(identity["payload"]["weights_hash"], "h");
        assert_eq!(identity["payload"]["template"], "tmpl");
        assert_eq!(
            source, source_before,
            "destination assignment never rewrites source evidence"
        );
    }
}

/// A drive whose scripted peer answers one re-feed with the given
/// measurement members and closing count, and the close it lands.
fn diverging_close(script: fn(std::os::fd::OwnedFd)) -> serde_json::Value {
    let (outcome, lines) = run_drive(Some(sealed_answer()), script);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands").clone();
    assert_eq!(close["kind"], "replay.closed");
    assert_eq!(
        close["payload"]["outcome"]["kind"], "diverged",
        "the differing path diverges: {close}"
    );
    close
}

fn answers(far: std::os::fd::OwnedFd, refed: &str) {
    let mut buf = vec![0u8; 65536];
    let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
    send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
}

fn draw_differs(far: std::os::fd::OwnedFd) {
    answers(far, DRAW_DIFFERS);
}

fn input_differs(far: std::os::fd::OwnedFd) {
    answers(far, INPUT_DIFFERS);
}

/// The sealed answer's path, [1, 2] appended and [3] drawn, recomputed
/// as 4 at the one draw and closing at resident 6, the terminator
/// included: the draw sits at 6 - 1 - 1 = 4.
const DRAW_DIFFERS: &str = concat!(
    r#"{"kind":"re_fed","body":{"emission":"yo","finish":"completed","#,
    r#""content":[{"type":"text","text":"yo"}],"#,
    r#""request":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}},"#,
    r#""measurement":{"input_tokens":[1,2],"output_tokens":[4],"#,
    r#""model":"art","weights_hash":"h"},"#,
    r#""resident":6,"capacity":64,"scale":null}}"#
);

/// The same path with the appended input re-tokenized as [1, 9]: the
/// second appended token sits at 4 - 2 + 1 = 3.
const INPUT_DIFFERS: &str = concat!(
    r#"{"kind":"re_fed","body":{"emission":"hi","finish":"completed","#,
    r#""content":[{"type":"text","text":"hi"}],"#,
    r#""request":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}},"#,
    r#""measurement":{"input_tokens":[1,9],"output_tokens":[3],"#,
    r#""model":"art","weights_hash":"h"},"#,
    r#""resident":6,"capacity":64,"scale":null}}"#
);

/// **A record whose input list is empty diverges at the input's first
/// position**, per `weaver-spu-Spec` section 4.6: the list crosses empty, the
/// SPU appends what its tokenizer gives for the string, and the comparison
/// names the first token the record does not hold.
///
/// Perturbation: drop the length half of the input comparison and the pass
/// certifies.
#[test]
fn an_empty_recorded_input_diverges_at_the_first_position() {
    fn took_an_empty_list(far: std::os::fd::OwnedFd) {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
        let directive: serde_json::Value =
            serde_json::from_slice(&buf[..n]).expect("the directive parses");
        assert_eq!(directive["input_tokens"], serde_json::json!([]));
        let refed = DRAW_DIFFERS.replace(r#""output_tokens":[4]"#, r#""output_tokens":[3]"#);
        send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
    }
    let answer = sealed_answer().replace(r#""input_tokens":[1,2]"#, r#""input_tokens":[]"#);
    let (outcome, lines) = run_drive(Some(answer), took_an_empty_list);
    assert!(outcome.is_ok());
    let outcome = &lines.last().expect("the close stands")["payload"]["outcome"];
    assert_eq!(outcome["kind"], "diverged");
    // Resident 6, less the terminator and one draw, less two of input.
    assert_eq!(outcome["divergence"]["position"], 2, "{outcome}");
    assert_eq!(outcome["divergence"]["recomputed"], 1, "{outcome}");
}

/// The kept count of a flush, or the start of an elision, that
/// [`resident_spu`] answers with a fault.
pub(crate) const CUT_FAULTS: u64 = 7;

/// A scripted SPU that holds a resident count, as the real one does: a
/// flush returns it to `keep`, an elision removes its span, and a re-feed
/// appends the input, the draws and the terminator. **It draws the
/// recorded path only where the re-feed starts at the resident the
/// source's generation started at**, and draws 9999 otherwise, which is
/// the device's behaviour the M1 run showed: the same rendered delta on a
/// different resident drew a different token.
pub(crate) fn resident_spu(far: std::os::fd::OwnedFd, mut resident: u64, starts: &[u64]) {
    let mut buf = vec![0u8; 65536];
    let mut refeeds = 0;
    while let Ok(n) = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
        if n == 0 {
            break;
        }
        let directive: serde_json::Value =
            serde_json::from_slice(&buf[..n]).expect("the directive parses");
        let answer = match directive["kind"].as_str() {
            Some("flush" | "elide")
                if directive["keep"] == CUT_FAULTS || directive["from"] == CUT_FAULTS =>
            {
                let report = crate::authorship::harness_report(
                    weaver_types::FaultCase::ResidencyDegraded,
                    "{}",
                );
                serde_json::to_string(&weaver_types::TokenAnswer::Fault(report)).expect("renders")
            }
            Some("flush") => {
                let before = resident;
                resident = directive["keep"].as_u64().expect("a keep");
                serde_json::to_string(&weaver_types::TokenAnswer::Flushed {
                    resident_before: before,
                    resident_after: resident,
                    scale: None,
                })
                .expect("renders")
            }
            Some("elide") => {
                let before = resident;
                let span = directive["to"].as_u64().unwrap() - directive["from"].as_u64().unwrap();
                resident -= span;
                serde_json::to_string(&weaver_types::TokenAnswer::Elided {
                    resident_before: before,
                    resident_after: resident,
                    scale: None,
                })
                .expect("renders")
            }
            Some("re_feed") => {
                let drawn = if starts.get(refeeds) == Some(&resident) {
                    3
                } else {
                    9999
                };
                refeeds += 1;
                resident += 2 + 1 + 1;
                format!(
                    concat!(
                        r#"{{"kind":"re_fed","body":{{"emission":"hi","finish":"completed","#,
                        r#""content":[{{"type":"text","text":"hi"}}],"#,
                        r#""request":{{"rendered":"hi","template":"tmpl","sampling":{{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}}},"#,
                        r#""measurement":{{"input_tokens":[1,2],"output_tokens":[{}],"#,
                        r#""model":"art","weights_hash":"h"}},"#,
                        r#""resident":{},"capacity":32768,"scale":null}}}}"#
                    ),
                    drawn, resident
                )
            }
            other => panic!("an unscripted directive: {other:?}"),
        };
        if send(far.as_raw_fd(), answer.as_bytes(), MsgFlags::empty()).is_err() {
            break;
        }
    }
}

/// One recorded generation of the sealed answer's shape, in `turn`, at
/// the sequences given, for building a longer holdings list.
pub(crate) fn generation(turn: &str, request: u64, measurement: u64) -> String {
    format!(
        concat!(
            r#"{{"envelope":{{"kind":"model.request","run":"r-1","turn":"{t}","sequence":"{a}"}},"#,
            r#""pairs":{{"rendered":"hi","template":"tmpl","sampling":{{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}}}}},"#,
            r#"{{"envelope":{{"kind":"model.measurement","run":"r-1","turn":"{t}","sequence":"{b}"}},"#,
            r#""pairs":{{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}}}"#
        ),
        t = turn,
        a = request,
        b = measurement
    )
}

pub(crate) fn holdings(events: &[String]) -> String {
    format!(
        "{}{}{}\n",
        r#"{"answer":{"replay":{"events":["#,
        events.join(","),
        r#"]}}}"#
    )
}

pub(crate) fn flush_event(sequence: u64, before: u64, after: u64) -> String {
    format!(
        r#"{{"envelope":{{"kind":"flush","run":"r-1","sequence":"{sequence}"}},"pairs":{{"resident_before":{before},"resident_after":{after}}}}}"#
    )
}

/// The M1 run's shape around its flush: turn 36 closed the resident at
/// 26551, the flush at 255 took it to 38, and turn 37 re-entered there.
fn m1_holdings(flush_before: u64) -> String {
    holdings(&[
        generation("t-36", 250, 252),
        flush_event(255, flush_before, 38),
        generation("t-37", 259, 261),
    ])
}

/// Turn 36 starts at 26547, so its re-feed of two input tokens, one draw
/// and the terminator closes at 26551, and turn 37 starts at 38.
fn m1_spu(far: std::os::fd::OwnedFd) {
    resident_spu(far, 26547, &[26547, 38]);
}

/// **The replay certifies past the flush, `m1-002`'s shape**, per
/// `diagnostic-replay-loop` section 2 as of 2026-09-26 (#673 item 1):
/// the recorded flush is reproduced through the seat between the two
/// turns with its counts, so turn 37 re-feeds onto the 38 tokens the
/// source's did and draws the recorded path, and the destination
/// records the flush where it fell.
///
/// Perturbation: drop the `"flush" | "elision"` arm from `group`, or the
/// `reproduce` call before each turn, and turn 37 re-feeds onto the
/// 26551 tokens of every earlier turn, draws 9999 and the pass diverges.
/// Watched under both.
#[test]
fn the_replay_certifies_past_the_flush() {
    let (outcome, lines) = run_drive(Some(m1_holdings(26551)), m1_spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(
        close["payload"]["outcome"]["kind"], "certified",
        "the post-flush turn certifies: {close}"
    );
    let kinds: Vec<&str> = lines.iter().filter_map(|l| l["kind"].as_str()).collect();
    let flush = kinds
        .iter()
        .position(|k| *k == "flush")
        .expect("the flush is recorded");
    let turns: Vec<usize> = kinds
        .iter()
        .enumerate()
        .filter(|(_, k)| **k == "turn.started")
        .map(|(i, _)| i)
        .collect();
    assert!(
        turns[0] < flush && flush < turns[1],
        "between the two turns, where the source's fell: {kinds:?}"
    );
    assert_eq!(lines[flush]["payload"]["resident_before"], 26551);
    assert_eq!(lines[flush]["payload"]["resident_after"], 38);
}

/// **A reproduction whose counts disagree with the record closes the pass
/// abandoned at identity, naming both**: the replay would otherwise go on
/// feeding a resident the source never held.
///
/// Perturbation: drop the comparison in `reproduce` and the pass walks on
/// and certifies over a flush that did not match.
#[test]
fn a_flush_that_disagrees_with_the_record_abandons_at_identity() {
    let (outcome, lines) = run_drive(Some(m1_holdings(26550)), m1_spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned");
    let detail = close["payload"]["outcome"]["reason"]["detail"]
        .as_str()
        .expect("a detail");
    assert!(
        detail.contains("26551") && detail.contains("26550"),
        "names both counts: {detail}"
    );
}

/// **An elision is reproduced the same way**, the source's other resident
/// edit: its span removed through the seat and its counts held.
///
/// Perturbation: drop the elision's branch in `group` and the later turn
/// re-feeds onto the unelided resident and diverges. Drop `elision` from
/// the diagnostic mapping and the event goes unrecorded while the pass
/// certifies, which the recorded-event assertion catches.
#[test]
fn the_replay_certifies_past_an_elision() {
    fn spu(far: std::os::fd::OwnedFd) {
        resident_spu(far, 100, &[100, 84]);
    }
    let elision = r#"{"envelope":{"kind":"elision","run":"r-1","sequence":"7"},"pairs":{"from":10,"to":30,"resident_before":104,"resident_after":84}}"#;
    let answer = holdings(&[
        generation("t-1", 4, 6),
        elision.to_string(),
        generation("t-2", 9, 11),
    ]);
    let (outcome, lines) = run_drive(Some(answer), spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");
    // The replay's own record holds the elision it performed, between the
    // two turns: a record that could not carry it would drop an act its
    // own loop performs, the flush's reason.
    let kinds: Vec<&str> = lines.iter().filter_map(|l| l["kind"].as_str()).collect();
    let elision = kinds
        .iter()
        .position(|k| *k == "elision")
        .unwrap_or_else(|| panic!("the elision is recorded: {kinds:?}"));
    let turns: Vec<usize> = kinds
        .iter()
        .enumerate()
        .filter(|(_, k)| **k == "turn.started")
        .map(|(i, _)| i)
        .collect();
    assert!(turns[0] < elision && elision < turns[1], "{kinds:?}");
    assert_eq!(lines[elision]["payload"]["from"], 10);
    assert_eq!(lines[elision]["payload"]["resident_after"], 84);
}

/// **An edit the record cannot place, or cannot count, refuses the
/// grouping before any forward pass**: a flush while a request stands
/// unpaired, and a flush holding no counts, as a source elected without
/// them would.
#[test]
fn an_edit_without_its_place_or_its_counts_refuses_the_grouping() {
    let inside = holdings(&[
        r#"{"envelope":{"kind":"model.request","run":"r-1","turn":"t-1","sequence":"4"},"pairs":{"rendered":"hi","template":"tmpl","sampling":{"temperature":0.7,"top_k":40,"top_p":0.95,"repetition_penalty":1.1,"repetition_window":64,"seed":37,"generation_seed":5}}}"#.to_string(),
        flush_event(5, 6, 3),
        r#"{"envelope":{"kind":"model.measurement","run":"r-1","turn":"t-1","sequence":"6"},"pairs":{"input_tokens":[1,2],"output_tokens":[3],"model":"art","weights_hash":"h"}}"#.to_string(),
    ]);
    let bare = holdings(&[
        generation("t-1", 4, 6),
        r#"{"envelope":{"kind":"flush","run":"r-1","sequence":"7"},"pairs":{}}"#.to_string(),
        generation("t-2", 9, 11),
    ]);
    for (answer, expected) in [
        (inside, "lands inside turn t-1"),
        (bare, "holds no resident_before"),
    ] {
        let (outcome, lines) = run_drive(Some(answer), idle_decode);
        assert!(outcome.is_ok());
        let close = lines.last().expect("the close stands");
        assert_eq!(close["payload"]["outcome"]["kind"], "abandoned");
        assert!(
            close["payload"]["outcome"]["reason"]["detail"]
                .as_str()
                .is_some_and(|d| d.contains(expected)),
            "{expected}: {close}"
        );
    }
}

/// conforms: diagnostic-identity-refuses-an-unaccounted-input
///
/// **A source whose open recorded `identity_prefix_unrecorded` does not
/// certify, and an unrelated fault does not stop one** (#690 item C2.8).
///
/// Perturbation: drop the fault arm from `group` and the first holdings
/// certify; match any fault case and the second abandons.
#[test]
fn an_unrecorded_opening_refuses_certification_and_another_fault_does_not() {
    let fault = |case: &str| {
        format!(
            r#"{{"envelope":{{"kind":"fault","run":"r-1","sequence":"2"}},"pairs":{{"case":"{case}"}}}}"#
        )
    };
    let unrecorded = holdings(&[fault("identity_prefix_unrecorded"), generation("t-1", 4, 6)]);
    let (outcome, lines) = run_drive(Some(unrecorded), idle_decode);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned", "{close}");
    assert!(
        close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("identity_prefix_unrecorded")),
        "{close}"
    );
    let unrelated = holdings(&[fault("recorder_commit_pressure"), generation("t-1", 4, 6)]);
    let (outcome, lines) = run_drive(Some(unrelated), answers_refed);
    assert!(outcome.is_ok());
    assert_eq!(
        lines.last().expect("the close stands")["payload"]["outcome"]["kind"],
        "certified"
    );
}

fn recall_event(sequence: u64, verb: &str) -> String {
    format!(
        concat!(
            r#"{{"envelope":{{"kind":"recall","run":"r-1","sequence":"{s}"}},"#,
            r#""pairs":{{"ask":{{"verb":"{v}"}},"returned":[],"count":0}}}}"#
        ),
        s = sequence,
        v = verb
    )
}

/// `m1-002`'s shape on a record new enough to carry the recall kind: the
/// enter's identity recall at the open, and between the flush and turn
/// 37's request, whatever `between` holds.
fn m1_recalled_holdings(between: &[String]) -> String {
    let mut events = vec![
        recall_event(1, "identity"),
        generation("t-36", 250, 252),
        flush_event(255, 26551, 38),
    ];
    events.extend_from_slice(between);
    events.push(generation("t-37", 259, 261));
    holdings(&events)
}

/// conforms: diagnostic-identity-refuses-an-unaccounted-input
///
/// **A post-flush request with no recall before it does not certify, on
/// a record that carries the recall kind** (#690 item C2.10), per
/// `diagnostic-replay-loop` section 2: the seat's recall is what the
/// re-entry was drawn from, and a record new enough to carry one and
/// holding none there cannot say what the post-flush input was. The
/// seat's recall certifies, and a recall of another ask does not stand
/// in for it. A record carrying no recall at all is read as older than
/// the kind and certifies as before, which
/// `the_replay_certifies_past_the_flush` holds.
///
/// Perturbation: drop the `carries_recall` refusal after the loop in
/// `group` and the first holdings certify; clear `flushed` on any recall
/// and the third certifies.
#[test]
fn a_post_flush_request_without_a_recall_refuses_certification() {
    let (outcome, lines) = run_drive(Some(m1_recalled_holdings(&[])), m1_spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned", "{close}");
    assert!(
        close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("flush at sequence 255") && d.contains("t-37")),
        "names the flush and the turn: {close}"
    );

    let (outcome, lines) = run_drive(
        Some(m1_recalled_holdings(&[recall_event(257, "recall")])),
        m1_spu,
    );
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");

    let (outcome, lines) = run_drive(
        Some(m1_recalled_holdings(&[recall_event(257, "identity")])),
        m1_spu,
    );
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned", "{close}");
}

/// A turnless `message.system` of `run`, as the member answers it.
fn prompt_event(run: &str, sequence: u64, text: &str) -> String {
    format!(
        concat!(
            r#"{{"envelope":{{"kind":"message.system","run":"{r}","sequence":"{s}"}},"#,
            r#""pairs":{{"role":"system","content":[{{"type":"text","text":"{t}"}}]}}}}"#
        ),
        r = run,
        s = sequence,
        t = text
    )
}

/// The chat's own identity recall, naming the sha256 of each prompt it seated.
fn seated_recall(seated: &[&str]) -> String {
    use sha2::Digest;
    let digests: Vec<String> = seated
        .iter()
        .map(|text| format!("{:x}", sha2::Sha256::digest(text.as_bytes())))
        .collect();
    format!(
        concat!(
            r#"{{"envelope":{{"kind":"recall","run":"r-1","sequence":"2"}},"#,
            r#""pairs":{{"ask":{{"verb":"identity"}},"returned":[],"seated":{}}}}}"#
        ),
        serde_json::to_string(&digests).expect("renders")
    )
}

/// The close of a replay over these holdings, and the kinds authored.
fn closed_over(
    events: &[String],
    spu: fn(std::os::fd::OwnedFd),
) -> (serde_json::Value, Vec<String>) {
    let (outcome, lines) = run_drive(Some(holdings(events)), spu);
    assert!(outcome.is_ok());
    let kinds = lines
        .iter()
        .map(|line| line["kind"].as_str().expect("a kind").to_string())
        .collect();
    let close = lines.last().expect("the close stands");
    (close["payload"]["outcome"].clone(), kinds)
}

/// The detail of an identity refusal, no identity and no turn authored.
fn refused_over(events: &[String]) -> String {
    let (outcome, kinds) = closed_over(events, idle_decode);
    assert_eq!(outcome["kind"], "abandoned", "{outcome}");
    assert!(
        !kinds
            .iter()
            .any(|k| k == "replay.identity" || k == "turn.started"),
        "{kinds:?}"
    );
    outcome["reason"]["detail"]
        .as_str()
        .expect("a detail")
        .into()
}

const CHAT_PROMPT: &str = "You are Karl.";

/// **A chat of an agent with a prompt certifies**, per
/// `diagnostic-replay-loop` section 2: the prompt's text stands only in the
/// `Seeding` run, so the holdings carry that run's one `message.system`, and it
/// passes wherever it lands, since the chat's recall names its digest. Of two
/// seedings the newest governs, as in the member's identity answer.
///
/// Perturbation: drop the `is_prefix` skip from `group` and each refuses as
/// spanning runs; take the oldest run in place of the newest and the last does.
#[test]
fn a_chat_with_the_prompt_its_recall_names_certifies() {
    let chat = [seated_recall(&[CHAT_PROMPT]), generation("t-1", 4, 6)];
    let prompt = prompt_event("r-0", 2, CHAT_PROMPT);
    let first = [std::slice::from_ref(&prompt), &chat[..]].concat();
    let last = [&chat[..], std::slice::from_ref(&prompt)].concat();
    let reseeded = [
        &[prompt_event("r-a", 2, "An older one."), prompt],
        &chat[..],
    ]
    .concat();
    for events in [first, last, reseeded] {
        let (outcome, kinds) = closed_over(&events, answers_refed);
        assert_eq!(outcome["kind"], "certified", "{outcome}");
        assert!(kinds.iter().any(|k| k == "replay.identity"), "{kinds:?}");
    }
}

/// **A chat with a prompt that flushes certifies where the seat recalled**, the
/// `/remember` loop's own shape, and refuses where it did not: the prompt's
/// identity recall is what says the record carries the kind, so the flush owes
/// one (section 2).
///
/// Perturbation: take `seated` from every recall, whatever its verb, and the
/// first refuses.
#[test]
fn a_chat_with_a_prompt_replays_past_its_flush() {
    let over = |between: &[String]| {
        let before = [
            prompt_event("r-0", 2, CHAT_PROMPT),
            seated_recall(&[CHAT_PROMPT]),
            generation("t-36", 250, 252),
            flush_event(255, 26551, 38),
        ];
        let events = [&before[..], between, &[generation("t-37", 259, 261)]].concat();
        closed_over(&events, m1_spu).0
    };
    let recalled = over(&[recall_event(257, "recall")]);
    assert_eq!(recalled["kind"], "certified", "{recalled}");
    let unrecalled = over(&[]);
    assert!(
        unrecalled["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("no recall between them")),
        "{unrecalled}"
    );
}

/// **A flush owes no recall once the source's state was lost** (section 2), in
/// the turn the `state_lost` fault follows and in every later one; a flush in
/// an earlier turn still owes one, and so does one no fault speaks for. The turn
/// that met the loss may have asked the model nothing.
///
/// Perturbations: ignore the fault, and the first two refuse; let it clear every
/// turn, and the third certifies; read the last turn that asked the model, and
/// the last certifies.
#[test]
fn a_flush_after_the_state_was_lost_owes_no_recall() {
    let lost = |sequence: u64| {
        format!(
            r#"{{"envelope":{{"kind":"fault","run":"r-1","sequence":"{sequence}"}},"pairs":{{"case":"state_lost"}}}}"#
        )
    };
    let over = |after: &[String]| {
        let before = [
            prompt_event("r-0", 2, CHAT_PROMPT),
            seated_recall(&[CHAT_PROMPT]),
            generation("t-36", 250, 252),
        ];
        closed_over(&[&before[..], after].concat(), m1_spu).0
    };
    let met = over(&[
        flush_event(255, 26551, 38),
        generation("t-37", 259, 261),
        lost(264),
    ]);
    assert_eq!(met["kind"], "certified", "{met}");
    let later = over(&[
        lost(254),
        flush_event(255, 26551, 38),
        generation("t-37", 259, 261),
    ]);
    assert_eq!(later["kind"], "certified", "{later}");
    let earlier = over(&[
        flush_event(255, 26551, 38),
        generation("t-37", 259, 261),
        generation("t-38", 265, 267),
        lost(270),
    ]);
    assert!(
        earlier["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("no recall between them")),
        "{earlier}"
    );
    let ended = r#"{"envelope":{"kind":"turn.closed","run":"r-1","turn":"t-38","sequence":"265"},"pairs":{"close":"ended"}}"#;
    let silent = over(&[
        flush_event(255, 26551, 38),
        generation("t-37", 259, 261),
        ended.to_string(),
        lost(270),
    ]);
    assert_eq!(silent["reason"], earlier["reason"], "{silent}");
}

/// **A prompt the source did not seat refuses at identity, and so does a
/// missing one**, before any forward pass: another text, a newer seeding than
/// the one the chat ran under, one of two messages, none at all, and a prompt
/// beside a source whose recall names none.
///
/// Perturbation: drop the call of `seats_the_recorded_prompt` and each
/// certifies; compare the lengths alone and the first two do.
#[test]
fn a_prompt_the_source_did_not_seat_refuses_at_identity() {
    let chat = [seated_recall(&[CHAT_PROMPT]), generation("t-1", 4, 6)];
    let with = |prompts: &[String]| refused_over(&[prompts, &chat[..]].concat());
    let right = prompt_event("r-0", 2, CHAT_PROMPT);
    let other = with(&[prompt_event("r-0", 2, "You are Anna.")]);
    assert!(other.contains("the source seated the prompt"), "{other}");
    let newer = with(&[right.clone(), prompt_event("r-2", 9, "You are Anna.")]);
    assert_eq!(newer, other, "the newest run's prompt is the one seated");
    let missing = with(&[]);
    assert!(missing.ends_with("the holdings carry []"), "{missing}");

    let two = [
        right.clone(),
        seated_recall(&[CHAT_PROMPT, "Answer briefly."]),
        generation("t-1", 4, 6),
    ];
    assert!(refused_over(&two).contains("the source seated the prompt"));

    let unnamed = refused_over(&[right, generation("t-1", 4, 6)]);
    assert!(unnamed.contains("names no prompt seated"), "{unnamed}");
}

/// **No other event of another run passes**: the seeding run's `load`, and a
/// `message.system` that carries a turn.
///
/// Perturbation: skip every `message.system`, or every event of a run other
/// than the first, and one of the two certifies.
#[test]
fn any_other_event_of_the_seeding_run_refuses() {
    let load = r#"{"envelope":{"kind":"load","run":"r-0","sequence":"1"},"pairs":{}}"#;
    let turned = concat!(
        r#"{"envelope":{"kind":"message.system","run":"r-0","turn":"t-0","sequence":"3"},"#,
        r#""pairs":{"role":"system","content":[]}}"#
    );
    for extra in [load, turned] {
        let detail = refused_over(&[
            prompt_event("r-0", 2, CHAT_PROMPT),
            extra.to_string(),
            seated_recall(&[CHAT_PROMPT]),
            generation("t-1", 4, 6),
        ]);
        assert!(detail.contains("the holdings span runs"), "{detail}");
    }
}

/// **A record that asked a further model refuses by name**, at either of its
/// two kinds: an agent with one is not replayed yet.
///
/// Perturbation: let the walk pass the kinds by, as it does a kind it does not
/// read, and the holdings certify.
#[test]
fn a_record_that_asked_a_further_model_refuses() {
    for kind in ["consult.request", "consult.output"] {
        let consulted = format!(
            r#"{{"envelope":{{"kind":"{kind}","run":"r-1","turn":"t-1","sequence":"5"}},"pairs":{{}}}}"#
        );
        let detail = refused_over(&[consulted, generation("t-1", 6, 8)]);
        assert!(
            detail.contains(&format!("the holdings carry a {kind} at sequence 5"))
                && detail.contains("a further model is not replayed yet"),
            "{detail}"
        );
    }
}

/// The source's `load` event as the holdings carry it, naming `turn_context`
/// where `elected` is given and carrying no such pair where it is not.
fn load_event(elected: Option<&str>) -> String {
    let pairs = match elected {
        Some(value) => format!(r#"{{"turn_context":"{value}"}}"#),
        None => "{}".to_string(),
    };
    format!(r#"{{"envelope":{{"kind":"load","run":"r-1","sequence":"0"}},"pairs":{pairs}}}"#)
}

/// **Holdings past the bound of one answer end the pass at once and say so**,
/// per `diagnostic-replay-loop` section 4: the close names the size and the
/// bound, no identity is authored, and no `recall`, since no event returned.
///
/// Perturbation: close with `ReplayAskUnanswered` there and the reason fails.
#[test]
fn an_answer_past_the_bound_abandons_naming_both_numbers() {
    let answer = r#"{"answer":{"replay":{"past-bound":{"bytes":20000000,"bound":16777216}}}}"#;
    let (outcome, lines) = run_drive(Some(format!("{answer}\n")), idle_decode);
    assert!(outcome.is_ok());
    let kinds: Vec<_> = lines.iter().map(|line| line["kind"].clone()).collect();
    assert_eq!(kinds, ["replay.opened", "replay.closed"]);
    assert_eq!(
        lines[1]["payload"]["outcome"],
        serde_json::json!({"kind": "abandoned", "reason": {
            "kind": "replay_answer_past_bound", "bytes": 20_000_000, "bound": 16_777_216
        }})
    );
}

/// **A flush in a run whose `load` names `turn_context` independent owes no
/// recall** (#423), per `diagnostic-replay-loop` section 2: under that
/// election the loop composes no re-entry, each turn's request carrying its
/// own delta onto the identity prefix, so no recalled provenance stands to be
/// accounted for. The route-A shape, a seated open's identity recall, a flush
/// and a turn with no recall between them, certifies where the load names
/// `independent`, and refuses as before where it names `continuous`, where it
/// carries no such pair and where the holdings carry no load.
///
/// Perturbation: drop the election from `group` and the independent case
/// abandons at identity naming the flush, and grant the exemption under every
/// load and the continuous case certifies. Watched to fail under each.
#[test]
fn a_flush_under_an_independent_load_owes_no_recall() {
    for (load, certifies) in [
        (Some(load_event(Some("independent"))), true),
        (Some(load_event(Some("continuous"))), false),
        (Some(load_event(None)), false),
        (None, false),
    ] {
        let mut events: Vec<String> = load.clone().into_iter().collect();
        events.extend([
            recall_event(1, "identity"),
            generation("t-36", 250, 252),
            flush_event(255, 26551, 38),
            generation("t-37", 259, 261),
        ]);
        let (outcome, lines) = run_drive(Some(holdings(&events)), m1_spu);
        assert!(outcome.is_ok());
        let close = lines.last().expect("the close stands");
        let expected = if certifies { "certified" } else { "abandoned" };
        assert_eq!(
            close["payload"]["outcome"]["kind"], expected,
            "load {load:?}: {close}"
        );
    }
}

fn ask_event(sequence: u64, ask: &str) -> String {
    format!(
        r#"{{"envelope":{{"kind":"loop.ask","run":"r-1","turn":"t-37","sequence":"{sequence}"}},"pairs":{{"ask":"{ask}"}}}}"#
    )
}

/// **The loop's own asks say what a flush owes** (#933), per
/// `diagnostic-replay-loop` section 2: on a record that holds them, a loop with
/// a prompt that flushes and asks for no recall certifies, and one that asked
/// for a recall after its flush refuses where the record holds none. An ask
/// from before the flush answers for nothing after it.
///
/// Perturbations: leave `carries_asks` false, and the first and the last
/// refuse; take the owed flush from no ask, and the second certifies; count an
/// ask while no flush stands open, and the fourth refuses; forget the ask at
/// the next flush, and the last pair certifies; keep it past its recall, and
/// the pair before does not.
#[test]
fn a_flush_owes_a_recall_only_where_the_loop_asked_for_one() {
    let over = |before: &[String], between: &[String]| {
        let events = [
            &[recall_event(1, "identity"), generation("t-36", 250, 252)],
            before,
            &[flush_event(255, 26551, 38)],
            between,
            &[generation("t-37", 259, 261)],
        ]
        .concat();
        closed_over(&events, m1_spu).0
    };
    for (before, between, certifies) in [
        (vec![], vec![ask_event(256, "flush")], true),
        (vec![], vec![ask_event(257, "recall")], false),
        (
            vec![],
            vec![recall_event(256, "recall"), ask_event(257, "recall")],
            true,
        ),
        (
            vec![recall_event(253, "recall"), ask_event(254, "recall")],
            vec![ask_event(256, "flush")],
            true,
        ),
    ] {
        let outcome = over(&before, &between);
        let expected = if certifies { "certified" } else { "abandoned" };
        assert_eq!(outcome["kind"], expected, "{between:?}: {outcome}");
        if !certifies {
            let detail = outcome["reason"]["detail"].as_str().expect("a detail");
            assert!(detail.contains("flush at sequence 255"), "{detail}");
        }
    }
    // Two flushes before one request, and a recall asked for between them: one
    // the record holds, one asked twice and recorded once, one it does not hold.
    // What it answered may stand in the input behind the second flush.
    let recall = || recall_event(254, "recall");
    let ask = || ask_event(255, "recall");
    for (between, expected) in [
        (vec![recall(), ask()], "certified"),
        (vec![ask(), recall(), ask()], "certified"),
        (vec![ask()], "abandoned"),
    ] {
        let events = [
            &[
                recall_event(1, "identity"),
                generation("t-36", 250, 252),
                flush_event(253, 26551, 38),
            ],
            &between[..],
            &[
                flush_event(256, 38, 38),
                ask_event(257, "flush"),
                generation("t-37", 259, 261),
            ],
        ]
        .concat();
        let (outcome, _) = closed_over(&events, m1_spu);
        assert_eq!(outcome["kind"], expected, "{between:?}: {outcome}");
    }
}

/// Answers the re-feed with the engine block `ENGINE_LOADED` names.
fn answers_on_an_engine(far: std::os::fd::OwnedFd) {
    let mut buf = vec![0u8; 65536];
    let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("takes the re-feed");
    let refed = format!(
        concat!(
            r#"{{"kind":"re_fed","body":{{"emission":"hi","finish":"completed","#,
            r#""content":[{{"type":"text","text":"hi"}}],"#,
            r#""request":{{"rendered":"hi","template":"tmpl","sampling":{}}},"#,
            r#""measurement":{{"input_tokens":[1,2],"output_tokens":[4],"#,
            r#""engine":{{"backend":"gguf","build":{{"ggml_version":"0.9.11","ggml_commit":"c1","libraries":[]}}}},"#,
            r#""model":"art","weights_hash":"h"}},"#,
            r#""resident":6,"capacity":64,"scale":null}}}}"#
        ),
        RECORDED
    );
    send(far.as_raw_fd(), refed.as_bytes(), MsgFlags::empty()).expect("answers");
}

/// **The engine is held to the record's before a token is judged** (#811), per
/// `diagnostic-replay-loop` section 3, step 1. The stand-in draws another token
/// than the record holds, so a case whose engine passes diverges, and one whose
/// engine differs in its name, its version or its commit is abandoned naming
/// the member and both values. A record that names no engine is not judged.
///
/// Perturbations: drop the engine's loop from `compare`, or drop any one of
/// `ENGINE_MEMBERS`, and a case diverges in place of abandoning; judge it after
/// the tokens and all three do.
#[test]
fn another_engine_abandons_at_identity_and_is_no_divergence() {
    let over = |engine: &str| {
        let answer = answer_with_sampling(RECORDED)
            .replace(r#""model":"art""#, &format!(r#"{engine}"model":"art""#));
        let (outcome, lines) = run_drive(Some(answer), answers_on_an_engine);
        assert!(outcome.is_ok());
        lines.last().expect("the close stands")["payload"]["outcome"].clone()
    };
    let named = |backend: &str, version: &str, commit: &str| {
        format!(
            r#""engine.backend":"{backend}","engine.build.ggml_version":"{version}","engine.build.ggml_commit":"{commit}","#
        )
    };
    for same in [named("gguf", "0.9.11", "c1"), String::new()] {
        let outcome = over(&same);
        assert_eq!(outcome["kind"], "diverged", "{outcome}");
    }
    for (engine, member, recorded, loaded) in [
        (
            named("native", "0.9.11", "c1"),
            "engine.backend",
            "native",
            "gguf",
        ),
        (
            named("gguf", "0.9.9", "c1"),
            "engine.build.ggml_version",
            "0.9.9",
            "0.9.11",
        ),
        (
            named("gguf", "0.9.11", "c0"),
            "engine.build.ggml_commit",
            "c0",
            "c1",
        ),
    ] {
        let outcome = over(&engine);
        assert_eq!(outcome["kind"], "abandoned", "{outcome}");
        let detail = outcome["reason"]["detail"].as_str().expect("a detail");
        for part in [member, recorded, loaded] {
            assert!(detail.contains(part), "{part}: {detail}");
        }
    }
}

/// conforms: diagnostic-identity-refuses-an-unaccounted-input
///
/// **Each flush needs its own recall**: the seat's recall after the
/// first flush accounts for turn 37's re-entry and not for turn 38's,
/// which follows a second flush with none, so the pass abandons naming
/// the second flush and its turn.
///
/// Perturbation: stop tracking flushes once a seat recall has been seen
/// and the second flush passes unaccounted, the pass reaching the walk.
#[test]
fn each_flush_needs_its_own_recall() {
    let events = vec![
        recall_event(1, "identity"),
        generation("t-36", 250, 252),
        flush_event(255, 26551, 38),
        recall_event(257, "recall"),
        generation("t-37", 259, 261),
        flush_event(262, 42, 20),
        generation("t-38", 264, 266),
    ];
    let (outcome, lines) = run_drive(Some(holdings(&events)), m1_spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned", "{close}");
    assert!(
        close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("flush at sequence 262") && d.contains("t-38")),
        "names the second flush and its turn: {close}"
    );
}

/// conforms: diagnostic-divergence-position-is-the-resident-length
#[test]
fn a_draw_divergence_names_the_resident_length_at_the_draw() {
    let close = diverging_close(draw_differs);
    let divergence = &close["payload"]["outcome"]["divergence"];
    assert_eq!(divergence["kind"], "token_path");
    // Perturbation: index the turn's identifiers instead and this reads
    // 2, the pre-ruling coordinate, one input's length below the key
    // the field row carries.
    assert_eq!(
        divergence["position"], 4,
        "the draw's resident length and not its index: {close}"
    );
    assert_eq!(divergence["recorded"], 3);
    assert_eq!(divergence["recomputed"], 4);
    assert!(divergence.get("recorded_text").is_none(), "{divergence}");
}

/// **The close carries the text the SPU spelled for the first difference**
/// (`weaver-diagnostic-Spec` section 3), a side it left out being absent.
///
/// Perturbation: change the two over, or drop them.
#[test]
fn a_divergence_carries_the_text_of_the_two_tokens() {
    let close = diverging_close(|far| {
        let spelled = r#""scale":null,"difference":{"recorded":" red","recomputed":" blue"}}}"#;
        answers(far, &DRAW_DIFFERS.replace(r#""scale":null}}"#, spelled));
    });
    let divergence = &close["payload"]["outcome"]["divergence"];
    assert_eq!(divergence["recorded_text"], " red", "{close}");
    assert_eq!(divergence["recomputed_text"], " blue");
    let close = diverging_close(|far| {
        let spelled = r#""scale":null,"difference":{"recomputed":"x"}}}"#;
        answers(far, &DRAW_DIFFERS.replace(r#""scale":null}}"#, spelled));
    });
    let divergence = &close["payload"]["outcome"]["divergence"];
    assert!(divergence.get("recorded_text").is_none(), "{close}");
    assert_eq!(divergence["recomputed_text"], "x");
}

/// conforms: diagnostic-divergence-position-is-the-resident-length
#[test]
fn an_input_divergence_names_the_tokens_resident_length() {
    let close = diverging_close(input_differs);
    let divergence = &close["payload"]["outcome"]["divergence"];
    assert_eq!(divergence["kind"], "token_path");
    // Perturbation: index the appended input from zero and this reads 1.
    assert_eq!(
        divergence["position"], 3,
        "the appended token's resident length and not its index: {close}"
    );
    assert_eq!(divergence["recorded"], 2);
    assert_eq!(divergence["recomputed"], 9);
}

pub(crate) fn turned_flush_event(sequence: u64, turn: &str, before: u64, after: u64) -> String {
    format!(
        r#"{{"envelope":{{"kind":"flush","run":"r-1","turn":"{turn}","sequence":"{sequence}"}},"pairs":{{"resident_before":{before},"resident_after":{after}}}}}"#
    )
}

/// The indices of each kind's lines in a destination record.
fn positions(lines: &[serde_json::Value], kind: &str) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line["kind"] == kind)
        .map(|(index, _)| index)
        .collect()
}

/// **A pass's flush replays inside its bracket, between the two
/// generations it fell between**, per `diagnostic-replay-loop` section 2
/// under version 2 of the loop seam: one turn decoded twice with a flush
/// between, the flush carrying the turn. The second generation re-feeds
/// onto the 38 tokens the source's did and draws the recorded path, and
/// the destination holds one bracket with the flush inside it.
///
/// Perturbation: place a turned edit as a turnless one, before the next
/// bracket, and the flush replays after the turn's close, the second
/// generation re-feeds onto 104 tokens, draws 9999 and the pass diverges.
/// Watched.
#[test]
fn a_pass_flush_between_two_decodes_replays_inside_the_bracket() {
    fn spu(far: std::os::fd::OwnedFd) {
        resident_spu(far, 100, &[100, 38]);
    }
    let answer = holdings(&[
        generation("t-1", 4, 6),
        turned_flush_event(7, "t-1", 104, 38),
        generation("t-1", 9, 11),
    ]);
    let (outcome, lines) = run_drive(Some(answer), spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");
    let started = positions(&lines, "turn.started");
    let closed = positions(&lines, "turn.closed");
    let flush = positions(&lines, "flush");
    assert_eq!(
        (started.len(), closed.len(), flush.len()),
        (1, 1, 1),
        "one bracket and one flush: {lines:?}"
    );
    let outputs = positions(&lines, "model.output");
    assert!(
        started[0] < outputs[0] && outputs[0] < flush[0] && flush[0] < outputs[1],
        "the flush between the two generations: {lines:?}"
    );
    assert!(flush[0] < closed[0], "inside the bracket: {lines:?}");
    assert_eq!(lines[flush[0]]["payload"]["resident_before"], 104);
    assert_eq!(lines[flush[0]]["payload"]["resident_after"], 38);
}

/// **A pass's flush before its first decode replays inside its bracket,
/// before that decode**, and one naming a pass that ran no generation
/// replays before the next bracket, that pass having none to replay.
///
/// Perturbation: leave every awaiting edit inside the next turn, and the
/// flush naming `t-2` replays inside `t-3`'s bracket; turn every awaiting
/// edit turnless, and the flush naming `t-3` replays before its bracket.
/// Watched under both.
#[test]
fn a_pass_flush_before_its_first_decode_replays_inside_its_bracket() {
    fn spu(far: std::os::fd::OwnedFd) {
        resident_spu(far, 100, &[100, 38, 20]);
    }
    let answer = holdings(&[
        generation("t-1", 4, 6),
        turned_flush_event(7, "t-2", 104, 38),
        generation("t-3", 9, 11),
        turned_flush_event(12, "t-4", 42, 20),
        generation("t-4", 13, 15),
    ]);
    let (outcome, lines) = run_drive(Some(answer), spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");
    let started = positions(&lines, "turn.started");
    let closed = positions(&lines, "turn.closed");
    let flush = positions(&lines, "flush");
    assert_eq!((started.len(), flush.len()), (3, 2), "{lines:?}");
    assert!(
        closed[0] < flush[0] && flush[0] < started[1],
        "the flush naming a pass with no generation falls between brackets: {lines:?}"
    );
    assert!(
        started[2] < flush[1] && flush[1] < closed[2],
        "the flush naming the next pass falls inside its bracket: {lines:?}"
    );
}

/// **A pass's flush naming a turn that already gave way to another
/// refuses the grouping**: the record does not place it.
#[test]
fn a_pass_flush_naming_an_earlier_turn_refuses_the_grouping() {
    let answer = holdings(&[
        generation("t-1", 4, 6),
        generation("t-2", 9, 11),
        turned_flush_event(12, "t-1", 104, 38),
    ]);
    let (outcome, lines) = run_drive(Some(answer), idle_decode);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned");
    assert!(
        close["payload"]["outcome"]["reason"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("names turn t-1 after another turn intervened")),
        "{close}"
    );
}

/// **A pass's flush whose counts disagree closes the bracket before the
/// pass abandons**, so the destination holds no `replay.closed` inside an
/// open turn.
///
/// Perturbation: drop the bracket's close from `reproduce_inside`'s
/// disagreement arm, and `replay.closed` lands with the turn still open.
/// Watched.
#[test]
fn a_disagreeing_pass_flush_closes_its_bracket_before_the_pass_abandons() {
    fn spu(far: std::os::fd::OwnedFd) {
        resident_spu(far, 100, &[100, 38]);
    }
    let answer = holdings(&[
        generation("t-1", 4, 6),
        turned_flush_event(7, "t-1", 103, 38),
        generation("t-1", 9, 11),
    ]);
    let (outcome, lines) = run_drive(Some(answer), spu);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "abandoned", "{close}");
    let closed = positions(&lines, "turn.closed");
    let flush = positions(&lines, "flush");
    assert_eq!(closed.len(), 1, "the bracket closes: {lines:?}");
    assert!(flush[0] < closed[0], "{lines:?}");
    assert_eq!(
        lines[closed[0]]["payload"],
        serde_json::json!({"close": "clean"}),
        "{lines:?}"
    );
}

/// Every directive the interim double heard, in order.
static INTERIM_HEARD: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

/// [`resident_spu`] that keeps each directive it hears.
fn interim_spu(far: std::os::fd::OwnedFd) {
    let (near, inner) = nix::sys::socket::socketpair(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::SeqPacket,
        None,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let relay = std::thread::spawn(move || resident_spu(inner, 100, &[100, 30]));
    let mut buf = vec![0u8; 65536];
    while let Ok(n) = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
        if n == 0 {
            break;
        }
        INTERIM_HEARD
            .lock()
            .unwrap()
            .push(serde_json::from_slice(&buf[..n]).expect("the directive parses"));
        send(near.as_raw_fd(), &buf[..n], MsgFlags::empty()).expect("relay the directive");
        let m = recv(near.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("the answer");
        if send(far.as_raw_fd(), &buf[..m], MsgFlags::empty()).is_err() {
            break;
        }
    }
    drop(near);
    relay.join().expect("the double ends");
}

/// **SCL-4's interim row: the replay of a record with a second scale sends
/// `scale` `null` on every re-feed and cut**, sends no `OpenScale` or
/// `CloseScale`, and refuses nothing for the adapter. The recorded
/// `model.context`, the request's `adapter` and the flush's scale ride the
/// holdings unread until the election act sends the recorded scale.
///
/// Perturbation: refuse a request carrying an `adapter`, or a holdings
/// event the walk does not know, and the pass abandons and this fails.
#[test]
fn the_interim_replay_sends_null_on_every_refeed_and_cut() {
    INTERIM_HEARD.lock().unwrap().clear();
    let adapted = |turn: &str, request: u64, measurement: u64| {
        generation(turn, request, measurement).replacen(
            r#""template":"tmpl","#,
            r#""template":"tmpl","adapter":{"artifact":"a.gguf","sha256":"ab","scale":0.5},"#,
            1,
        )
    };
    let context = r#"{"envelope":{"kind":"model.context","run":"r-1","sequence":"3"},"pairs":{"scale":0.5,"adapter":{"artifact":"a.gguf","sha256":"ab"},"prefix":[1],"placement":[]}}"#;
    let flush = r#"{"envelope":{"kind":"flush","run":"r-1","sequence":"8"},"pairs":{"resident_before":104,"resident_after":30,"scale":0.5}}"#;
    let answer = holdings(&[
        context.to_string(),
        adapted("t-1", 4, 6),
        flush.to_string(),
        adapted("t-2", 9, 11),
    ]);
    let (outcome, lines) = run_drive(Some(answer), interim_spu);
    assert!(outcome.is_ok(), "{outcome:?}");
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");
    let heard = INTERIM_HEARD.lock().unwrap().clone();
    let kinds: Vec<&str> = heard.iter().filter_map(|d| d["kind"].as_str()).collect();
    assert_eq!(kinds, vec!["re_feed", "flush", "re_feed"], "{heard:?}");
    for directive in &heard {
        assert!(
            directive
                .get("scale")
                .is_some_and(serde_json::Value::is_null),
            "{directive}"
        );
    }
}

/// **Holdings that carry a call's list of changed files replay as they did
/// without it** (`weaver-gate-shell-con-contract` section 3): a `tool.files`
/// event of the turn is passed by. Perturbation: refuse a kind the walk does
/// not read, and the pass abandons.
#[test]
fn a_calls_file_list_in_the_holdings_is_passed_by() {
    let list = concat!(
        r#"{"envelope":{"kind":"tool.files","run":"r-1","turn":"t-1","sequence":"5"},"pairs":{}},"#,
        r#"{"envelope":{"kind":"model.measurement""#
    );
    let held = sealed_answer().replace(r#"{"envelope":{"kind":"model.measurement""#, list);
    assert_ne!(held, sealed_answer());
    let (outcome, lines) = run_drive(Some(held), answers_refed);
    assert!(outcome.is_ok());
    let close = lines.last().expect("the close stands");
    assert_eq!(close["payload"]["outcome"]["kind"], "certified", "{close}");
}
