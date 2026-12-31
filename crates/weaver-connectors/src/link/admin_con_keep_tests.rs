//! **The save points kept, asked over the link** (`weaver-link-Spec` section
//! 6): a running admin-con between a stand-in for Weaver Web and the fake
//! service.

use super::admin_con_rig::{Running, Service, Trace, prompt_config};
use super::admin_con_tests::{admission_show, answer_to, frame_line};
use super::admin_service::{self, SavePointMark};
use super::fake_server::FakeServer;
use super::frames::{FromClient, Principal, ToClient, VerbFault, capability};
use serde_json::json;
use tokio::io::AsyncWriteExt;

fn mark(digit: &str) -> SavePointMark {
    SavePointMark {
        save_point: digit.repeat(64),
        owner: "person".to_owned(),
    }
}

fn frame(
    id: u64,
    keep: Option<u64>,
    mark: Option<SavePointMark>,
    unmark: Option<SavePointMark>,
) -> ToClient {
    ToClient::KeepSavePoints {
        id,
        principal: Principal::Server,
        keep,
        mark,
        unmark,
    }
}

/// **At version 14 the hello states `keep` and each form is answered by a
/// `verb` frame**; none or two of the three, a value out of shape and a
/// `verb` frame naming the line are `not_started`, nothing sent, the link
/// standing. A service of version 13 has no `keep` in its hello and is sent
/// nothing.
///
/// Perturbations: state `keep` at every hello, take the first of two, lay
/// a mark where one is to be lifted, or leave the line out of those a `verb` frame may not name.
#[tokio::test]
async fn admin_con_carries_the_keep_frame_at_version_14() {
    for (version, keeps) in [(13, false), (14, true)] {
        let server = FakeServer::start().await;
        let trace = Trace::new();
        let lines = admin_service::lines(version);
        let service = Service::new(&lines, "unloaded");
        service.fake.with(|s| {
            s.speaks = version;
            s.save_points = json!({"kind": "save_points", "lines": [{"sha256": "a".repeat(64)}]});
        });
        let _con = Running::start(prompt_config(&server, &trace), service.clone());
        let (hello, mut reader, mut write) = server.admit_hello(15).await;
        let FromClient::Hello { capabilities, .. } = hello else {
            panic!("{hello:?}");
        };
        let capabilities = capabilities.unwrap_or_default();
        assert_eq!(
            capabilities.contains(&capability::KEEP.to_owned()),
            keeps,
            "{version}: {capabilities:?}"
        );
        admission_show(&mut reader, &mut write).await;

        if !keeps {
            write
                .write_all(&frame_line(&frame(1, Some(2), None, None)))
                .await
                .unwrap();
            let FromClient::Verb {
                error: Some(fault), ..
            } = answer_to(&mut reader, 1).await
            else {
                panic!("a fault is due");
            };
            assert_eq!(fault.kind, VerbFault::OUTSIDE_CEILING, "{fault:?}");
            assert!(service.fake.with(|s| s.keeps.is_empty()));
            continue;
        }

        for (id, sent, kind) in [
            (1, frame(1, Some(2), None, None), "save_points_kept"),
            (2, frame(2, None, Some(mark("a")), None), "save_points_kept"),
            (
                3,
                frame(3, None, Some(mark("b")), None),
                "save_point_not_here",
            ),
            (4, frame(4, None, None, Some(mark("a"))), "save_points_kept"),
        ] {
            write.write_all(&frame_line(&sent)).await.unwrap();
            let FromClient::Verb {
                outcome: Some(outcome),
                error: None,
                ..
            } = answer_to(&mut reader, id).await
            else {
                panic!("an outcome is due for {id}");
            };
            assert_eq!(outcome.verb, "keep-save-points");
            assert_eq!(outcome.answer.expect("an answer")["kind"], kind, "{id}");
        }
        for (id, sent) in [
            (10, frame(10, None, None, None)),
            (11, frame(11, Some(2), Some(mark("a")), None)),
            (12, frame(12, None, Some(mark("a")), Some(mark("a")))),
            (13, frame(13, Some(0), None, None)),
            (14, frame(14, None, Some(mark("A")), None)),
            (
                15,
                ToClient::Verb {
                    id: 15,
                    verb: "keep-save-points".into(),
                    principal: Principal::Server,
                },
            ),
        ] {
            write.write_all(&frame_line(&sent)).await.unwrap();
            let FromClient::Verb {
                outcome: None,
                error: Some(fault),
                ..
            } = answer_to(&mut reader, id).await
            else {
                panic!("a fault is due for {id}");
            };
            assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{id}: {fault:?}");
            // The `verb` frame is refused by admin-con, not by the service.
            if id == 15 {
                assert!(fault.message.contains("own frame"), "{fault:?}");
            }
        }
        assert_eq!(service.fake.with(|s| s.keeps.len()), 4);
        assert!(service.fake.with(|s| s.marks.is_empty()), "it was lifted");
        // The link stands: the next ask is answered.
        write
            .write_all(&frame_line(&frame(20, Some(7), None, None)))
            .await
            .unwrap();
        assert!(matches!(
            answer_to(&mut reader, 20).await,
            FromClient::Verb { error: None, .. }
        ));
        assert_eq!(service.fake.with(|s| s.keep), 7);
    }
}
