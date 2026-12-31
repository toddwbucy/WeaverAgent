//! **A replay through admin-con's invoker** (`weaver-link-Spec` section 5;
//! `weaver-admin-operator-contract` section 8.21): the stream it is handed,
//! sent to the fake service in the contract's frames.

use super::admin_con::Invoker;
use super::admin_service::{self, sha256_hex};
use super::entries::Entries;
use super::fake_service::FakeService;
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::replay::{Elect, Line, Named, Source};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

const AGENT: &str = "karl";

/// The contract's own figure (section 8.20), written here and not read from
/// the code, so that a change of either is seen.
const FRAME_BYTES: usize = 262_144;

/// `length` bytes, no two frames of them alike.
pub(super) fn stream(length: usize) -> Vec<u8> {
    (0..length).map(|i| (i / 7 + i / 4099) as u8).collect()
}

pub(super) fn named(bytes: &[u8]) -> Named {
    Named {
        line: Line::Replay,
        source: Source {
            session: "s-karl".into(),
            run: "2026-12-30T04:19:02.113Z-karl-0123456789abcdef".into(),
            through: 7,
        },
        session: "s-karl.replay-1".into(),
        go_on: Value::Null,
        elect: Elect {
            readout: false,
            surprisal: true,
            field: None,
        },
        bytes: bytes.len() as u64,
        sha256: sha256_hex(bytes),
    }
}

fn service(speaks: u64) -> (FakeService, ServiceInvoker, Entries) {
    let fake = FakeService::start(&admin_service::lines(speaks), "unloaded");
    fake.with(|s| s.speaks = speaks);
    let mut invoker = ServiceInvoker::new(&fake.socket, AGENT, SOON);
    invoker.poll = Duration::from_millis(50);
    let entries = Entries::new("admin-con");
    invoker.attach(&entries);
    (fake, invoker, entries)
}

async fn replay(
    invoker: &ServiceInvoker,
    named: &Named,
    bytes: &[u8],
) -> Result<VerbOutcome, VerbFault> {
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    };
    tokio::time::timeout(SOON, Invoker::replay(invoker, AGENT, named, bytes, &person))
        .await
        .unwrap()
}

/// **A stream goes to the service whole, in frames of the contract**: each of
/// 262144 bytes and the last what remains, in order, and the ask names their
/// number beside what the server named. The answer is the root program's own.
///
/// Perturbations: cut the stream elsewhere, or send a frame twice.
#[tokio::test]
async fn a_stream_goes_to_the_service_in_the_contracts_frames() {
    for (length, sizes) in [
        (1, vec![1]),
        (FRAME_BYTES, vec![FRAME_BYTES]),
        (2 * FRAME_BYTES + 5, vec![FRAME_BYTES, FRAME_BYTES, 5]),
    ] {
        let (fake, invoker, entries) = service(13);
        assert_eq!(invoker.grants().await.unwrap().len(), 24);
        assert!(invoker.speaks_replay());
        let answer = json!({"kind": "replaying", "run": "r-9", "turns": 7});
        fake.with(|s| s.replay_answer = (0, answer.clone()));
        let bytes = stream(length);
        let named = named(&bytes);
        let outcome = replay(&invoker, &named, &bytes).await.unwrap();
        assert_eq!(outcome.verb, "replay");
        assert_eq!(outcome.exit_code, Some(0));
        assert_eq!(outcome.answer, Some(answer));
        let (asks, frames) = fake.with(|s| (s.replays.clone(), s.replay_frames.clone()));
        assert_eq!(
            asks,
            [json!({
                "source": {"session": "s-karl", "run": named.source.run, "through": 7},
                "session": "s-karl.replay-1",
                "go_on": null,
                "elect": {"readout": false, "surprisal": true, "field": null},
                "frames": sizes.len(),
                "bytes": length,
                "sha256": sha256_hex(&bytes),
                "principal": {"kind": "person", "person_id": "pe-0123456789abcdef"},
            })]
        );
        let came: Vec<(u64, usize)> = frames.iter().map(|(n, b)| (*n, b.len())).collect();
        assert_eq!(came, (1..).zip(sizes).collect::<Vec<_>>());
        assert!(frames.into_iter().flat_map(|(_, b)| b).eq(bytes));
        assert!(entries.pending().is_empty(), "{:?}", entries.pending());
    }
}

/// **A root program that answers early is heard**: its final line in place of
/// a `fed` is the ask's answer, untouched, and no further frame is sent.
#[tokio::test]
async fn an_answer_before_the_last_frame_is_the_asks_answer() {
    let (fake, invoker, entries) = service(13);
    let refusal = json!({"kind": "replay_refused", "cause": "input"});
    fake.with(|s| {
        s.replay_answer = (1, refusal.clone());
        s.replay_early = Some(1);
    });
    let bytes = stream(3 * FRAME_BYTES);
    let outcome = replay(&invoker, &named(&bytes), &bytes).await.unwrap();
    assert_eq!(
        (outcome.exit_code, outcome.answer),
        (Some(1), Some(refusal))
    );
    assert_eq!(fake.with(|s| s.replay_frames.len()), 1);
    assert!(entries.pending().is_empty(), "{:?}", entries.pending());
}

/// **A connection lost between two frames is a drop**: the run is read by the
/// service's `run` answer, as every verb's is, and its end is the answer.
#[tokio::test]
async fn a_service_lost_between_frames_is_read_by_its_run() {
    let (fake, invoker, _entries) = service(13);
    fake.with(|s| {
        s.replay_answer = (1, json!({"kind": "replay_refused", "cause": "frame"}));
        s.replay_cut = Some(1);
    });
    let bytes = stream(3 * FRAME_BYTES);
    let outcome = replay(&invoker, &named(&bytes), &bytes).await.unwrap();
    assert_eq!(outcome.answer.unwrap()["cause"], "frame");
    assert_eq!(fake.with(|s| s.replay_frames.len()), 1);
}

/// **A service below version 13 is sent no replay**, and states none. It is
/// asked the connector's own version, 15 since 2026-12-31, once more, and
/// held at 11 from then on.
#[tokio::test]
async fn a_version_11_service_is_sent_no_replay() {
    let (fake, invoker, _entries) = service(11);
    assert_eq!(invoker.grants().await.unwrap().len(), 23);
    invoker.grants().await.unwrap();
    assert_eq!(fake.with(|s| s.asked.clone()), [15, 11, 15, 11]);
    assert!(!invoker.speaks_replay());
    let bytes = stream(9);
    let fault = replay(&invoker, &named(&bytes), &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED);
    assert!(fault.message.contains("no replay"), "{fault:?}");
    assert!(fake.with(|s| s.replays.is_empty()));
}

/// **A service of version 12 alone is opened at 11**, since admin-con does not
/// speak 12. Perturbation: take the highest version named, and the second
/// opening asks 12.
#[tokio::test]
async fn a_service_of_version_12_is_opened_at_11() {
    let dir = crate::test_dir::socket_dir().unwrap();
    let socket = dir.path().join(crate::test_dir::SOCKET);
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let served = tokio::spawn(async move {
        let mut asked = Vec::new();
        for answer in [
            json!({"refused": {"word": "version_unknown", "detail": "d",
                "versions": (1..=12).collect::<Vec<u64>>()}}),
            json!({"open": {"version": 11, "instance": "0123456789abcdef"}}),
        ] {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tokio::io::BufReader::new(stream);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            let opening: Value = serde_json::from_str(&line).unwrap();
            asked.push(opening["weaver_admin"]["version"].as_u64().unwrap());
            let answer = format!("{answer}\n");
            stream.get_mut().write_all(answer.as_bytes()).await.unwrap();
        }
        asked
    });
    let invoker = ServiceInvoker::new(&socket, AGENT, SOON);
    let _ = tokio::time::timeout(SOON, invoker.grants())
        .await
        .expect("the opening ends");
    let asked = tokio::time::timeout(SOON, served)
        .await
        .expect("both openings came");
    assert_eq!(asked.unwrap(), [15, 11]);
    assert_eq!(invoker.version(), Some(11));
}
