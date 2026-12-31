//! Test-only: a loop asking the further models by name
//! (`weaver-coordinator-loop-contract` section 2.2, row 19), over the real
//! runner and board, from the enter that stands the arms to the record and
//! the unload. The stand-in SPUs log what each is sent.

use super::seated::{Entered, SPU_CHILD, Seating, enter_over};
use super::stop::{cases, dialed, of, say, say_beside, stop};
use super::*;
use nix::sys::socket::{MsgFlags, recv, send};
use serde_json::{Value, json};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

const ASKS_BY_NAME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/loop-wires-consults.py"
);

/// The request block the stand-in answers with, spelled as no serializer
/// here would spell it, so a splice is told from a rendering.
const REQUEST: &str = r#"{"template":"llama","z":1,"a":[2, 3]}"#;

/// **The stand-in SPU**, the decoder's and each further model's. The artifact
/// it admits says how it behaves, and it logs each directive under that name.
/// Any other run returns at once.
#[test]
fn consult_ask_spu_child() {
    let Some(root) = std::env::var_os(SPU_CHILD) else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    // SAFETY: the two child ends `fork_organ` placed for this process.
    let lifecycle = unsafe { OwnedFd::from_raw_fd(3) };
    let decode = unsafe { OwnedFd::from_raw_fd(4) };
    let take = |fd: &OwnedFd| -> Option<Vec<u8>> {
        let mut bytes = vec![0; weaver_types::MAX_ENVELOPE_BYTES];
        match recv(fd.as_raw_fd(), &mut bytes, MsgFlags::empty()) {
            Ok(0) | Err(_) => None,
            Ok(n) => Some(bytes[..n].to_vec()),
        }
    };
    let put = |fd: &OwnedFd, bytes: Vec<u8>| {
        let _ = send(fd.as_raw_fd(), &bytes, MsgFlags::MSG_NOSIGNAL);
    };
    let answer = |exchange, payload| {
        put(
            &lifecycle,
            serde_json::to_vec(&OrganEnvelope {
                exchange,
                position: Position::Close,
                payload,
            })
            .unwrap(),
        );
    };

    let admit: Value = serde_json::from_slice(&take(&lifecycle).expect("Admit")).unwrap();
    let exchange: ExchangeId = serde_json::from_value(admit["exchange"].clone()).unwrap();
    let binding = &admit["payload"]["body"]["instruction"]["decoder"];
    let artifact = binding["model-binding"]["artifact"]
        .as_str()
        .or_else(|| binding["model_binding"]["artifact"].as_str())
        .unwrap_or_else(|| panic!("no artifact in {admit}"))
        .to_string();
    answer(
        exchange,
        weaver_types::Payload::Answer(LifecycleAnswer::Admitted),
    );
    let note = |line: Value| {
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(root.join(format!("log-{artifact}.ndjson")))
            .unwrap()
            .write_all(format!("{line}\n").as_bytes())
            .unwrap();
    };
    let TokenDirective::Open { session, .. } =
        serde_json::from_slice(&take(&decode).expect("Open")).expect("Open parses")
    else {
        panic!("Open follows Admit");
    };
    let raw = |text: String| serde_json::value::RawValue::from_string(text).unwrap();
    put(
        &decode,
        serde_json::to_vec(&TokenAnswer::Opened(weaver_types::Opened {
            session,
            prefix_tokens: 1,
            capacity: 100,
            // A limit of its own, so an arm's is told from the decoder's.
            generation_limit: match artifact.as_str() {
                "stand-in" => 7,
                _ => 9,
            },
            terminal_tokens: 1,
            request: raw(json!({ "rendered": "", "template": "llama" }).to_string()),
            measurement: raw(json!({
                "model": "m", "weights_hash": "h", "adapter": null, "engine": null,
                "device": null, "prefix_token_ids": [1],
                "blocks": [{ "label": "identity-prefix", "start": 0, "end": 0 }],
            })
            .to_string()),
        }))
        .unwrap(),
    );

    let refusal = |fd: &OwnedFd, refusal: weaver_types::TokenRefusal| {
        put(fd, serde_json::to_vec(&refusal).unwrap());
    };
    let reply = |fd: &OwnedFd, answer: TokenAnswer| {
        put(fd, serde_json::to_vec(&answer).unwrap());
    };
    let mut generations = 0;
    while let Some(bytes) = take(&decode) {
        let sent: Value = serde_json::from_slice(&bytes).unwrap();
        note(sent);
        let mut finish = weaver_types::Finish::Completed;
        match serde_json::from_slice::<TokenDirective>(&bytes).expect("a directive") {
            TokenDirective::Flush { .. } => {
                match artifact.as_str() {
                    "dies-at-flush" => std::process::exit(0),
                    "refuses-flush" => refusal(&decode, weaver_types::TokenRefusal::NotOpen),
                    _ => reply(
                        &decode,
                        TokenAnswer::Flushed {
                            resident_before: 50,
                            resident_after: 1,
                            scale: None,
                        },
                    ),
                }
                continue;
            }
            TokenDirective::AppendAndGenerate { .. } => generations += 1,
            _ => continue,
        }
        match artifact.as_str() {
            "dies" => {
                eprintln!("{}", json!({"said": "going"}));
                super::consults::end_by_a_signal();
            }
            "refuses" if generations == 1 => {
                refusal(
                    &decode,
                    weaver_types::TokenRefusal::Overflow {
                        resident: 90,
                        requested: 20,
                        capacity: 100,
                    },
                );
                continue;
            }
            "faults" => {
                let report = crate::authorship::harness_report(
                    weaver_types::FaultCase::DeviceFaultDuringGeneration,
                    "{\"further\":true}",
                );
                reply(&decode, TokenAnswer::Fault(report));
                continue;
            }
            "waits" => {
                note(serde_json::from_slice(&take(&decode).expect("Cancel")).unwrap());
                finish = weaver_types::Finish::Stopped;
            }
            _ => {}
        }
        let tokens = artifact.len() as u64;
        reply(
            &decode,
            TokenAnswer::Generated(weaver_types::Generation {
                unrecovered: vec![],
                content: vec![weaver_traits::ContentBlock::ToolCall(
                    weaver_traits::ToolCall {
                        name: "calculator".into(),
                        arguments: "{}".into(),
                    },
                )]
                .into_iter()
                .filter(|_| artifact != "stand-in")
                .collect(),
                emission: format!("{artifact} says"),
                finish,
                resident: 10 + tokens,
                capacity: 100,
                invalid_utf8: match artifact.as_str() {
                    "first" => vec![weaver_types::InvalidUtf8 {
                        at: 1,
                        bytes: "ff".into(),
                    }],
                    _ => Vec::new(),
                },
                request: raw(REQUEST.into()),
                measurement: raw(format!(r#"{{"model":"{artifact}","output_tokens":[2]}}"#)),
                scale: None,
                difference: None,
            }),
        );
        // A cancel that crossed the close is answered at rest.
        if artifact == "late" {
            reply(&decode, TokenAnswer::AtRest);
        }
    }
    let Some(release) = take(&lifecycle) else {
        return;
    };
    let release: OrganEnvelope = serde_json::from_slice(&release).expect("Release parses");
    note(json!({"released": true}));
    answer(
        release.exchange,
        weaver_types::Payload::Answer(LifecycleAnswer::Released),
    );
}

/// A serving run whose declaration names `consults`, under the asking wires.
fn entered(consults: &[(&str, &str)]) -> Entered {
    enter_over(Seating {
        wires: Some(std::path::Path::new(ASKS_BY_NAME)),
        consults,
        stand_in: Some("lifecycle::tests::consult_ask::consult_ask_spu_child"),
        ..Seating::default()
    })
}

/// What the stand-in of `artifact` was sent, in order.
fn sent(entered: &Entered, artifact: &str) -> Vec<Value> {
    std::fs::read_to_string(entered.root.0.join(format!("log-{artifact}.ndjson")))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a log line"))
        .collect()
}

fn verbs(entered: &Entered, artifact: &str) -> Vec<String> {
    sent(entered, artifact)
        .iter()
        .map(|line| match line["kind"].as_str() {
            Some(kind) => kind.to_string(),
            None => line.to_string(),
        })
        .collect()
}

/// A value as it reads once spelled, the floats of a sampling included.
fn spelled<T: serde::Serialize>(value: T) -> Value {
    serde_json::from_str(&serde_json::to_string(&value).unwrap()).unwrap()
}

/// What the loop said its asks came to.
fn told(answer: &Value) -> Value {
    assert_eq!(answer["kind"], "answered", "{answer}");
    serde_json::from_str(answer["text"].as_str().expect("a text")).expect("the loop's JSON")
}

/// The faults' accounts, each with its subsystem and whether it is turned.
fn faults(events: &[Value]) -> Vec<(String, bool, Value)> {
    of(events, "fault")
        .iter()
        .map(|event| {
            (
                event["subsystem"].as_str().unwrap().to_string(),
                !event["turn"].is_null(),
                event["payload"].clone(),
            )
        })
        .collect()
}

const TWO: &[(&str, &str)] = &[("a", "first"), ("b", "second")];

fn said(text: &str) -> Value {
    json!([{"role": "user", "content": [{"type": "text", "text": text}]}])
}

/// **Two further models asked by name in one pass each answer their own**,
/// each ask flushed to nothing first and sent its messages alone, with no
/// tool schema, under the arm's own defaults with the ask's sampling over
/// them and the arm's token limit. The record holds each as `consult.request`
/// and `consult.output`, the request block spliced as the SPU spelled it, and
/// no message, tool event or `model.*` event of theirs; a call in an answer
/// is not run; and the decoder is sent its own delta alone, its contexts
/// untouched.
///
/// Perturbations: send no flush; ask on the decoder's channel; carry the
/// decoder's sampling or token limit; author a consult's answer as a message
/// or as `model.output`; note the generation in the decoder's contexts.
#[test]
fn two_further_models_answer_their_own_and_nobody_else_sees_it() {
    let mut entered = entered(TWO);
    let came = told(&say(&mut entered, 1, "a b a*"));
    let answer = |text: &str| json!({"text": text, "finish": "completed"});
    assert_eq!(
        came["came"],
        json!([
            answer("first says"),
            answer("second says"),
            answer("first says")
        ])
    );
    assert_eq!(came["main"]["text"], "stand-in says");
    assert_eq!(
        came["fullness"],
        json!([null, null]),
        "the decoder's context has had no generation"
    );

    let (load_sampling, max_tokens) = {
        let run = super::stop::run(&mut entered);
        let arm = &run.consults[0];
        assert_eq!(arm.contexts.fullness(None), Some((15, 100)));
        (arm.sampling, arm.generation_limit)
    };
    assert_eq!(max_tokens, 9);
    assert_eq!(load_sampling.seed, 23);
    let first = sent(&entered, "first");
    assert_eq!(
        verbs(&entered, "first"),
        [
            "flush",
            "append_and_generate",
            "flush",
            "append_and_generate"
        ]
    );
    assert_eq!(
        first[0],
        spelled(TokenDirective::Flush {
            keep: 0,
            scale: None
        })
    );
    let asked = |text: &str, sampling: weaver_types::Sampling| {
        spelled(TokenDirective::AppendAndGenerate {
            turn: weaver_types::TurnKey("t-1".into()),
            delta: serde_json::from_value(said(text)).unwrap(),
            tool_schemas: Vec::new(),
            sampling,
            max_tokens,
            scale: None,
        })
    };
    assert_eq!(first[1], asked("q0", load_sampling));
    let seeded = weaver_types::Sampling {
        seed: 9,
        ..load_sampling
    };
    assert_eq!(first[3], asked("q2", seeded));
    assert_eq!(sent(&entered, "second")[1], asked("q1", load_sampling));
    assert_eq!(verbs(&entered, "stand-in"), ["append_and_generate"]);

    let events = entered.events();
    let raw = std::fs::read_to_string(entered.root.0.join("trace.ndjson")).unwrap();
    assert!(
        raw.contains(&format!(r#""name":"a","request":{REQUEST}"#)),
        "the request block is spliced"
    );
    let outputs = of(&events, "consult.output");
    assert_eq!(
        outputs[0]["payload"],
        json!({
            "name": "a", "emission": "first says", "finish": "completed",
            "resident": 15, "capacity": 100,
            "measurement": {"model": "first", "output_tokens": [2]},
            "invalid_utf8": [{"at": 1, "bytes": "ff"}],
        })
    );
    assert_eq!(
        outputs[1]["payload"],
        json!({
            "name": "b", "emission": "second says", "finish": "completed",
            "resident": 16, "capacity": 100,
            "measurement": {"model": "second", "output_tokens": [2]},
        })
    );
    let requests = of(&events, "consult.request");
    assert_eq!(
        requests[1]["payload"],
        json!({"name": "b", "request": serde_json::from_str::<Value>(REQUEST).unwrap()})
    );
    for event in requests.iter().chain(&outputs) {
        assert_eq!(event["subsystem"], "spu_decoder", "{event}");
        assert_eq!(event["turn"], "t-1", "{event}");
    }
    // Each ask's events in order: the request, the output, the loop.ask.
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .filter(|kind| kind.starts_with("consult.") || *kind == "loop.ask")
        .collect();
    assert_eq!(
        kinds[1..4],
        ["consult.request", "consult.output", "loop.ask"],
        "after the fullness ask"
    );
    for (kind, count) in [
        ("message.user", 1),
        ("message.assistant", 1),
        ("model.request", 1),
        ("model.output", 1),
        ("model.measurement", 1),
        ("flush", 0),
        ("tool.call.started", 0),
        ("fault", 0),
    ] {
        assert_eq!(of(&events, kind).len(), count, "{kind}");
    }
}

/// **A pass consults the further models 8 times over all of them**: the ninth
/// returns the cap, nothing runs, and the pass stays open for its decode and
/// its end. The next pass counts from none.
///
/// Perturbations: count for each model; keep the count across passes.
#[test]
fn a_pass_consults_eight_times_over_all_the_further_models() {
    let mut entered = entered(TWO);
    let came = told(&say(&mut entered, 1, "a b a b a b a b a"));
    let came = came["came"].as_array().unwrap();
    assert_eq!(came[7]["text"], "second says", "{came:?}");
    assert_eq!(came[8], json!({"capped": 8}));
    let generated = |entered: &Entered| {
        ["first", "second"]
            .map(|artifact| {
                verbs(entered, artifact)
                    .iter()
                    .filter(|verb| *verb == "append_and_generate")
                    .count()
            })
            .iter()
            .sum::<usize>()
    };
    assert_eq!(generated(&entered), 8);
    let again = told(&say(&mut entered, 2, "a"));
    assert_eq!(again["came"][0]["text"], "first says");
    let events = entered.events();
    assert_eq!(of(&events, "consult.output").len(), 9);
    assert_eq!(of(&events, "turn.closed")[0]["payload"]["close"], "clean");
}

/// **A name the declaration does not hold, and an SPU's refusal, leave the
/// pass open**: the loop is told which, a refusal stands on the record under
/// the model's name with the ask it answered, and the decode after works, as
/// the next consult of the same model does. A refused flush is refused the
/// same way, and nothing is generated.
///
/// Perturbations: halt the pass on the refusal; author it as the decoder's;
/// mark the arm lost on it.
#[test]
fn a_refused_consult_leaves_the_pass_open() {
    let mut entered = entered(&[("a", "refuses"), ("b", "refuses-flush")]);
    let came = told(&say(&mut entered, 1, "nobody a b a"));
    assert_eq!(
        came["came"],
        json!([
            {"refused": "unknown_name"},
            {"refused": "overflow"},
            {"refused": "not_open"},
            {"text": "refuses says", "finish": "completed"},
        ])
    );
    assert_eq!(came["main"]["text"], "stand-in says");
    assert_eq!(verbs(&entered, "refuses-flush"), ["flush"]);
    let sampling = super::stop::run(&mut entered).consults[0].sampling;
    let events = entered.events();
    let refusals: Vec<Value> = of(&events, "refusal")
        .iter()
        .map(|event| event["payload"].clone())
        .collect();
    assert_eq!(
        refusals,
        [
            spelled(weaver_types::RefusalRecord::Consult {
                name: "a".into(),
                asked: weaver_types::TokenAsk::AppendAndGenerate {
                    sampling,
                    max_tokens: 9,
                    scale: None,
                },
                refusal: weaver_types::TokenRefusal::Overflow {
                    resident: 90,
                    requested: 20,
                    capacity: 100,
                },
            }),
            spelled(weaver_types::RefusalRecord::Consult {
                name: "b".into(),
                asked: weaver_types::TokenAsk::Flush {
                    keep: 0,
                    scale: None
                },
                refusal: weaver_types::TokenRefusal::NotOpen,
            }),
        ]
    );
    assert!(of(&events, "fault").is_empty());
    assert_eq!(of(&events, "consult.output").len(), 1);
    assert_eq!(of(&events, "turn.closed")[0]["payload"]["close"], "clean");
}

/// **A further model that dies answers `lost`, with one fault inside the
/// turn**, its last word with it, and from then on without another; the pass
/// goes on, the other model answers, and the unload ends the dead one with no
/// second fault. One that dies at its flush is lost the same way. One whose
/// SPU reports a `Fault` has that report authored as a decode's is, and is
/// lost after it, with no death of its own.
///
/// Perturbations: author the fault at each ask; halt the pass; keep asking a
/// lost arm; fault again at the release.
#[test]
fn a_further_model_that_dies_is_lost_once() {
    let mut entered = entered(&[
        ("a", "dies"),
        ("b", "dies-at-flush"),
        ("c", "faults"),
        ("d", "first"),
    ]);
    let came = told(&say(&mut entered, 1, "a a b c c d"));
    let lost = json!({"refused": "lost"});
    assert_eq!(
        came["came"],
        json!([lost, lost, lost, lost, lost, {"text": "first says", "finish": "completed"}])
    );
    assert_eq!(came["main"]["text"], "stand-in says");
    let again = told(&say(&mut entered, 2, "a b c"));
    assert_eq!(again["came"], json!([lost, lost, lost]));
    assert_eq!(
        verbs(&entered, "faults"),
        ["flush", "append_and_generate"],
        "a lost model is sent nothing"
    );
    let run = super::stop::run(&mut entered);
    leave(run, None, false).expect("the leave runs whole");
    assert_eq!(verbs(&entered, "first").len(), 3, "released with the rest");
    let events = entered.events();
    let seen = faults(&events);
    assert_eq!(seen.len(), 3, "{seen:?}");
    let organ = |name: &str, last_word: Option<Value>| {
        let mut account = json!({
            "organ": "consult", "name": name, "death": "its channel was lost in a consult",
        });
        if let Some(word) = last_word {
            account["last_word"] = word;
            account["signal"] = "SIGTERM".into();
        } else {
            account["exit_status"] = 0.into();
        }
        account
    };
    for (at, name, word) in [(0, "a", Some(json!({"said": "going"}))), (1, "b", None)] {
        assert_eq!(seen[at].0, "coordinator");
        assert!(seen[at].1, "inside the turn");
        assert_eq!(seen[at].2["case"], "organ_death_observed");
        assert_eq!(seen[at].2["account"], organ(name, word));
    }
    assert_eq!(seen[2].0, "spu");
    assert!(seen[2].1);
    assert_eq!(seen[2].2["case"], "device_fault_during_generation");
    assert_eq!(of(&events, "turn.closed")[0]["payload"]["close"], "clean");
}

/// **A cancel that crossed a close leaves an answer the next ask reads past**:
/// the flush waits for its own.
///
/// Perturbation: take any answer but `Flushed` as the channel lost.
#[test]
fn a_late_answer_at_rest_is_read_past() {
    let mut entered = entered(&[("a", "late")]);
    let came = told(&say(&mut entered, 1, "a a"));
    assert_eq!(came["came"][1]["text"], "late says", "{came}");
    assert!(of(&entered.events(), "fault").is_empty());
}

/// **A person's stop ends a running consult as it ends a decode**: `Cancel`
/// crosses the arm's channel and never the decoder's, the partial answer is
/// on the record with finish `stopped`, the pass halts on the directive and
/// asks nothing more of any model, and the next message's consult is served.
///
/// Perturbations: cancel on the decoder's channel, and the arm waits for
/// good; answer the partial text to the loop; go on to the decode.
#[test]
fn a_stop_cancels_the_consult_on_its_own_channel() {
    let mut entered = entered(&[("a", "waits"), ("b", "first")]);
    let (mut admin, stopper) = dialed(Duration::from_millis(400), stop());
    let answer = say_beside(&mut entered, 1, "a b", &mut admin);
    let (_, stopped) = stopper.join().expect("the stopper");
    assert_eq!(answer["kind"], "stopped", "{answer}");
    assert_eq!(answer["reason"], "the operator stopped the turn");
    assert!(
        matches!(
            stopped,
            Some(weaver_types::Payload::Answer(
                LifecycleAnswer::TurnAborted { .. }
            ))
        ),
        "{stopped:?}"
    );
    assert_eq!(
        verbs(&entered, "waits"),
        ["flush", "append_and_generate", "cancel"]
    );
    assert!(sent(&entered, "stand-in").is_empty());
    assert!(sent(&entered, "first").is_empty());
    let next = told(&say(&mut entered, 2, "b"));
    assert_eq!(next["came"][0]["text"], "first says");
    let events = entered.events();
    let output = of(&events, "consult.output")[0].clone();
    assert_eq!(output["payload"]["finish"], "stopped");
    assert_eq!(output["payload"]["emission"], "waits says");
    let asks = of(&events, "loop.ask");
    let consults: Vec<Value> = asks
        .iter()
        .filter(|ask| ask["turn"] == "t-1" && ask["payload"]["ask"] == "consult")
        .map(|ask| ask["payload"]["value"].clone())
        .collect();
    assert_eq!(
        consults,
        [
            json!({"halted": "directive"}),
            json!({"halted": "directive"})
        ]
    );
    assert_eq!(
        of(&events, "turn.closed")[0]["payload"]["reason"],
        "directive"
    );
    assert!(cases(&events).is_empty(), "{:?}", cases(&events));
}

/// **A forced unload ends a running consult as it ends a decode**: the arm's
/// channel is cancelled, the partial answer recorded, and the pass halts on
/// the unload.
///
/// Perturbation: cancel on the decoder's channel.
#[test]
fn a_forced_unload_cancels_the_consult_on_its_own_channel() {
    let mut entered = entered(&[("a", "waits")]);
    let (mut admin, leaver) = dialed(
        Duration::from_millis(400),
        LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 1000 },
            forced: true,
            rollback: false,
        },
    );
    let line = json!({ "text": "a" }).to_string();
    entered
        .harness
        .serve_turn(
            test_exchange(),
            weaver_types::TurnFrame::carry(line.as_bytes()),
            &mut admin,
        )
        .expect("service goes on to the leave");
    assert_eq!(
        verbs(&entered, "waits"),
        ["flush", "append_and_generate", "cancel"]
    );
    assert!(sent(&entered, "stand-in").is_empty());
    let events = entered.events();
    assert_eq!(
        of(&events, "consult.output")[0]["payload"]["finish"],
        "stopped"
    );
    assert_eq!(of(&events, "turn.closed")[0]["payload"]["reason"], "unload");
    let asks: Vec<Value> = of(&events, "loop.ask")
        .iter()
        .filter(|ask| ask["payload"]["ask"] == "consult")
        .map(|ask| ask["payload"]["value"].clone())
        .collect();
    assert_eq!(asks, [json!({"halted": "unload"})]);
    super::stop::run(&mut entered).leave = None;
    drop(admin);
    let _ = leaver.join();
}
