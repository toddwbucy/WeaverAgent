//! Test-only: the further models of a load, from the enter to the unload,
//! against stand-in SPU processes that log what reaches them. The gate binary
//! does not exist, so a load whose models all stand refuses at the gate's
//! fork, with every SPU standing and in the run.

use super::*;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;

/// The variable that turns [`consult_spu_child`] into the stand-in SPU,
/// naming the directory it logs into. Set only by the wrapper script.
const CHILD: &str = "WEAVER_COORDINATOR_CONSULT_SPU_CHILD";

/// One line of the log, in one write, so the processes' lines never mix.
fn note(root: &std::path::Path, line: serde_json::Value) {
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(root.join("log.ndjson"))
        .unwrap()
        .write_all(format!("{line}\n").as_bytes())
        .unwrap();
}

/// **The stand-in SPU**, the decoder's and each further model's. It logs its
/// admit, its open, its decode end's closing and its release, and behaves as
/// the artifact it was asked to admit names. Any other run returns at once.
#[test]
fn consult_spu_child() {
    use nix::sys::socket::{MsgFlags, recv, send};
    let Some(root) = std::env::var_os(CHILD) else {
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

    let admit = take(&lifecycle).expect("Admit");
    let admit: serde_json::Value = serde_json::from_slice(&admit).unwrap();
    let exchange: ExchangeId = serde_json::from_value(admit["exchange"].clone()).unwrap();
    let instruction = admit["payload"]["body"]["instruction"].clone();
    let artifact = instruction["decoder"]["model-binding"]["artifact"]
        .as_str()
        .or_else(|| instruction["decoder"]["model_binding"]["artifact"].as_str())
        .unwrap_or_else(|| panic!("no artifact in {admit}"))
        .to_string();
    let pid = std::process::id();
    let line = |event: &str| serde_json::json!({"event": event, "model": artifact, "pid": pid});
    let mut admitted = line("admit");
    admitted["instruction"] = instruction.clone();
    admitted["devices"] = std::env::var("CUDA_VISIBLE_DEVICES").unwrap().into();
    admitted["ordinal"] = exchange.ordinal.into();
    note(&root, admitted);
    if artifact == "talks" || artifact == "refuses-admit" {
        eprintln!("{}", serde_json::json!({"said": artifact}));
    }
    if artifact == "exec-failed" {
        // The channels stay open in a child of this process until it has
        // exited, so its status stands when the coordinator reads it.
        std::process::Command::new("sleep")
            .arg("0.5")
            .spawn()
            .unwrap();
        std::process::exit(crate::spawn::EXEC_FAILED);
    }
    if artifact == "killed-at-admit" {
        end_by_a_signal();
    }
    if artifact == "refuses-admit" {
        answer(
            exchange,
            weaver_types::Payload::Refusal(LifecycleRefusal::DeviceCannotAdmit),
        );
        // It waits to be ended, as a process whose refusal left it running.
        std::thread::sleep(std::time::Duration::from_secs(60));
        return;
    }
    answer(
        exchange,
        weaver_types::Payload::Answer(LifecycleAnswer::Admitted),
    );

    let TokenDirective::Open {
        session,
        messages,
        column_ask,
    } = serde_json::from_slice(&take(&decode).expect("Open")).expect("Open parses")
    else {
        panic!("Open follows Admit");
    };
    let mut opened = line("open");
    opened["session"] = session.0.clone().into();
    opened["messages"] = messages.len().into();
    opened["column_ask"] = column_ask.into();
    note(&root, opened);
    if artifact == "refuses-open" {
        put(
            &decode,
            serde_json::to_vec(&weaver_types::TokenRefusal::NotOpen).unwrap(),
        );
        std::thread::sleep(std::time::Duration::from_secs(60));
        return;
    }
    let raw = |value: serde_json::Value| {
        serde_json::value::RawValue::from_string(value.to_string()).unwrap()
    };
    let capacity = instruction["decoder"]["tunable-values"]["context-capacity"]
        .as_f64()
        .or_else(|| instruction["decoder"]["tunable_values"]["context-capacity"].as_f64())
        .unwrap_or(100.0) as u64;
    // A prefix of as many tokens as the process's device, so each arm's
    // contexts can be told apart.
    let prefix: u64 = std::env::var("CUDA_VISIBLE_DEVICES")
        .unwrap()
        .parse()
        .unwrap();
    put(
        &decode,
        serde_json::to_vec(&TokenAnswer::Opened(weaver_types::Opened {
            session,
            prefix_tokens: prefix,
            capacity,
            generation_limit: capacity / 4,
            terminal_tokens: 1,
            request: raw(serde_json::json!({ "rendered": "", "template": "llama" })),
            measurement: raw(serde_json::json!({
                "model": "m", "weights_hash": "h", "adapter": null, "engine": null,
                "device": null, "prefix_token_ids": vec![1; prefix as usize],
                "blocks": [{ "label": "identity-prefix", "start": 0, "end": 0 }],
            })),
        }))
        .unwrap(),
    );

    while take(&decode).is_some() {}
    note(&root, line("decode-closed"));
    let Some(release) = take(&lifecycle) else {
        return;
    };
    let release: OrganEnvelope = serde_json::from_slice(&release).expect("Release parses");
    let mut released = line("release");
    released["ordinal"] = release.exchange.ordinal.into();
    note(&root, released);
    match artifact.as_str() {
        "lost-at-release" => end_by_a_signal(),
        "mute-at-release" => std::thread::sleep(std::time::Duration::from_secs(60)),
        _ => answer(
            release.exchange,
            weaver_types::Payload::Answer(LifecycleAnswer::Released),
        ),
    }
}

/// A process that a signal ends, as the kernel's kill for memory does.
pub(super) fn end_by_a_signal() -> ! {
    let _ = nix::sys::signal::raise(nix::sys::signal::Signal::SIGTERM);
    unreachable!("the signal ends it")
}

/// What a load is stood over.
#[derive(Default)]
struct Loading<'a> {
    /// Each further model: its name, its artifact, which names the stand-in's
    /// behaviour, and its device. Its seed is its device.
    consults: &'a [(&'a str, &'a str, u32)],
    classify: bool,
    diagnostic: bool,
    plays_on: bool,
}

struct Loaded {
    coordinator: Coordinator,
    run: Option<Box<Run>>,
    refusal: LifecycleRefusal,
    before_load: bool,
    root: crate::scratch::Scratch,
    _coordination: crate::scratch::Scratch,
}

impl Loaded {
    fn log(&self) -> Vec<serde_json::Value> {
        std::fs::read_to_string(self.root.0.join("log.ndjson"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    /// The log as `event model`, in the order written.
    fn walk(&self) -> Vec<String> {
        self.log()
            .iter()
            .map(|line| {
                let event = line["event"].as_str().unwrap();
                match line["model"].as_str() {
                    Some(model) => format!("{event} {model}"),
                    None => event.to_string(),
                }
            })
            .collect()
    }

    fn pid(&self, model: &str) -> nix::unistd::Pid {
        let line = self
            .log()
            .into_iter()
            .find(|line| line["model"] == model)
            .unwrap_or_else(|| panic!("no process of {model}"));
        nix::unistd::Pid::from_raw(line["pid"].as_i64().unwrap() as i32)
    }

    /// No child of this test's is left, running or waiting to be reaped.
    fn assert_gone(&self, model: &str) {
        assert_eq!(
            nix::sys::wait::waitpid(self.pid(model), Some(nix::sys::wait::WaitPidFlag::WNOHANG)),
            Err(nix::errno::Errno::ECHILD),
            "{model}'s process is left"
        );
    }

    fn run(&mut self) -> &mut Run {
        self.run.as_mut().expect("the run stands")
    }

    /// The record's events, once the run is gone.
    fn events(&mut self) -> Vec<serde_json::Value> {
        self.run = None;
        std::fs::read_to_string(self.root.0.join("trace.ndjson"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("an event"))
            .collect()
    }

    fn faults(&mut self) -> Vec<serde_json::Value> {
        self.events()
            .iter()
            .filter(|event| event["kind"] == "fault")
            .map(|event| {
                assert!(event["turn"].is_null(), "{event}");
                assert_eq!(event["payload"]["case"], "organ_death_observed");
                event["payload"]["account"].clone()
            })
            .collect()
    }
}

fn model(artifact: &str, device: u32) -> weaver_types::ModelBinding {
    weaver_types::ModelBinding {
        artifact: weaver_types::ArtifactRef(artifact.into()),
        devices: vec![weaver_types::DeviceOrdinal(device)],
        sha256: None,
        file_type: None,
        adapter: None,
    }
}

fn consult_values(device: u32) -> std::collections::BTreeMap<String, f64> {
    let mut values = crate::lifecycle::test_tunable_values();
    values.insert("seed".into(), f64::from(device));
    values.insert("context-capacity".into(), f64::from(device) * 1000.0);
    values
}

/// A serving enter over the stand-ins, with no state member.
fn load(loading: Loading<'_>) -> Loaded {
    let tag = format!(
        "weaver-consults-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let root = crate::scratch::dir(tag.clone());
    let coordination = crate::scratch::dir(format!("{tag}-c"));
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let script = |name: &str, body: String| {
        let path = root.0.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        path
    };
    let spu = script(
        "spu",
        format!(
            "export {CHILD}={}\nexec {} --exact \
             lifecycle::tests::consults::consult_spu_child --nocapture -q",
            quote(root.0.to_str().unwrap()),
            quote(std::env::current_exe().unwrap().to_str().unwrap()),
        ),
    );
    let log = quote(root.0.join("log.ndjson").to_str().unwrap());
    let classify = loading.classify.then(|| {
        let ready = serde_json::to_string(&weaver_types::LabelAnswer::Ready).unwrap();
        script(
            "classify",
            format!(
                "echo '{{\"event\":\"classify\"}}' >> {log}\nprintf '%s' '{ready}' >&3\n\
                 read x <&3\necho '{{\"event\":\"classify-ended\"}}' >> {log}"
            ),
        )
    });
    let mut coordinator = Coordinator {
        coordination: crate::channel::bind_coordination(&coordination.0.join("c.sock"))
            .expect("bind"),
        organs: OrganBinaries {
            loop_launch: some_launch(),
            classify,
            spu,
            gate: "/nonexistent/weaver-gate".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::BeforeEnter,
        composer: Some(weaver_trace::LoopIdentity::compiled("test")),
    };
    let sink = crate::scratch::mirrored_sink(&root.0.join("trace.ndjson"));
    let mut decoder_values = crate::lifecycle::test_tunable_values();
    decoder_values.insert("context-capacity".into(), 400.0);
    let serving = weaver_types::EnterBinding::Serving {
        gate_instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        shell: None,
        shell_con: None,
        turn_tool_seconds: 180,
    };
    let mut payload = weaver_types::EnterPayload {
        loops: Vec::new(),
        session: SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        spu_instruction: Some(weaver_types::SpuInstruction {
            classify: loading.classify.then(|| weaver_types::ClassifyInstruction {
                max_tokens: None,
                model_binding: model("labels", 0),
            }),
            decoder: weaver_types::DecoderInstruction {
                model_binding: model("decoder", 0),
                residual_readout_election: false,
                field_election: None,
                surprisal_election: false,
                refeed_permission: false,
                column_permission: false,
                tunable_values: decoder_values,
            },
            consults: loading
                .consults
                .iter()
                .map(|(name, artifact, device)| {
                    let consult = weaver_types::ConsultInstruction {
                        model_binding: model(artifact, *device),
                        tunable_values: consult_values(*device),
                    };
                    (name.to_string(), consult)
                })
                .collect(),
        }),
        binding: serving,
        state_store: weaver_types::StateStore::default(),
        declaration: String::new(),
        restore: None,
        reset: None,
        stack: Default::default(),
        cause: weaver_types::Cause { uid: 0 },
        operator: 1000,
        library_path: None,
        drain_bound: None,
        wind_down_bound: None,
        state_election: weaver_types::StateElection {
            all_kinds: false,
            keys: Vec::new(),
            carried: Vec::new(),
        },
        turn_context: weaver_types::TurnContext::Continuous,
        wires: Some(weaver_types::WiresElection {
            file: "/nonexistent/wires.py".into(),
            sha256: "a".repeat(64),
        }),
        schema: None,
        acts: None,
        conversations: Vec::new(),
        land_changes: false,
        replay: None,
    };
    if loading.diagnostic {
        payload.binding = weaver_types::EnterBinding::Diagnostic;
        payload.wires = None;
    }
    let mut handed = Handed::default();
    if loading.plays_on {
        let (named, streams) = super::feed::streams("You are Karl.", &[1], None);
        payload.replay = Some(named);
        payload.restore = Some(lineage(&"a".repeat(64), "r-9", 5, 1));
        handed.replay = Some(super::seeding::memfd_holding(
            &streams,
            super::seeding::every_seal(),
        ));
    }
    let (run, refusal, before_load) = match coordinator.enter_handed(payload, Some(sink), handed) {
        Ok(_) => panic!("no gate stands here"),
        Err(EnterFailure::BeforeLoad(refusal)) => (None, refusal, true),
        Err(EnterFailure::AfterLoad(run, refusal)) => (Some(run), refusal, false),
    };
    Loaded {
        coordinator,
        run,
        refusal,
        before_load,
        root,
        _coordination: coordination,
    }
}

const TWO: &[(&str, &str, u32)] = &[("b", "second", 2), ("a", "first", 1)];

/// **The further models stand in the order of their names, each one whole,
/// after the decoder and before the classifier**, each admitted as its own
/// binding and values less the sampling names, on its own devices, and opened
/// on the run's session with no message and no column ask. The arm keeps what
/// its `Opened` answered and its six defaults. Perturbations: stand them after
/// the classifier's arm; open them before admitting the next is done (walk the
/// names in reverse); hand `consults` or the whole tunable values on in the
/// admit; give them the decoder's devices.
#[test]
fn the_further_models_stand_after_the_decoder_and_before_the_classifier() {
    let mut loaded = load(Loading {
        consults: TWO,
        classify: true,
        ..Loading::default()
    });
    assert!(
        !matches!(loaded.refusal, LifecycleRefusal::ConsultRefused { .. }),
        "{:?}",
        loaded.refusal
    );
    assert_eq!(
        loaded.walk(),
        [
            "admit decoder",
            "open decoder",
            "admit first",
            "open first",
            "admit second",
            "open second",
            "classify",
        ]
    );
    let log = loaded.log();
    let of = |event: &str, model: &str| {
        log.iter()
            .find(|line| line["event"] == event && line["model"] == model)
            .unwrap()
    };
    let admit = of("admit", "second");
    let mut values = consult_values(2);
    values.retain(|name, _| name == "context-capacity");
    let expected = weaver_types::SpuInstruction {
        decoder: weaver_types::DecoderInstruction {
            model_binding: model("second", 2),
            residual_readout_election: false,
            field_election: None,
            surprisal_election: false,
            refeed_permission: false,
            column_permission: false,
            tunable_values: values,
        },
        classify: None,
        consults: Default::default(),
    };
    assert_eq!(
        admit["instruction"],
        serde_json::to_value(expected).unwrap()
    );
    assert_eq!(admit["devices"], "2");
    assert_eq!(admit["ordinal"], 1);
    assert!(
        of("admit", "decoder")["instruction"]
            .get("consults")
            .is_none(),
        "the decoder's admit names no further model"
    );
    let open = of("open", "second");
    assert_eq!(open["session"], "s-1");
    assert_eq!(open["messages"], 0);
    assert_eq!(open["column_ask"], false);

    let arms = &loaded.run().consults;
    assert_eq!(
        arms.iter().map(|arm| arm.name.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    for (arm, device) in arms.iter().zip([1u32, 2]) {
        let capacity = u64::from(device) * 1000;
        assert_eq!(arm.ordinal, 1);
        assert_eq!(arm.generation_limit, capacity / 4);
        assert_eq!(arm.contexts.prefix(None), u64::from(device));
        assert_eq!(arm.sampling.seed, u64::from(device));
    }
    let _ = leave(loaded.run(), None, true);
}

/// **The unload releases the further models in the reverse of their order**,
/// after the classifier and before the decoder, each with its decode end
/// closed first, and leaves no process; the `unload` record keeps its shape.
/// Perturbations: release them in their order; release them after the
/// decoder; drop the `consults::release` call, and the processes are left.
#[test]
fn an_unload_releases_the_further_models_in_reverse_and_leaves_no_process() {
    let mut loaded = load(Loading {
        consults: TWO,
        classify: true,
        ..Loading::default()
    });
    let stood = loaded.walk().len();
    leave(loaded.run(), None, false).expect("the leave runs whole");
    assert_eq!(
        loaded.walk()[stood..],
        [
            "classify-ended",
            "decode-closed second",
            "release second",
            "decode-closed first",
            "release first",
            "decode-closed decoder",
            "release decoder",
        ]
    );
    for line in loaded.log() {
        if line["event"] == "release" {
            let wanted = 2;
            assert_eq!(line["ordinal"], wanted, "{line}");
        }
    }
    for process in ["first", "second", "decoder"] {
        loaded.assert_gone(process);
    }
    assert!(loaded.run().consults.is_empty());
    let events = loaded.events();
    let unload = events.iter().find(|e| e["kind"] == "unload").unwrap();
    assert_eq!(
        unload["payload"]["release"],
        serde_json::json!({"spu": "confirmed"})
    );
    assert!(events.iter().all(|event| event["kind"] != "fault"));
}

/// **A further model that does not stand refuses the load whole**, under its
/// name and the refusal the decoder gives for the same failure, after one
/// turnless fault; no later one is started, its own process is ended at once,
/// and the rollback's leave ends the rest. Perturbations: go on past the one
/// that failed; author no fault; leave the failed process running; answer the
/// reason bare; read no death status, and the exec's row refuses
/// `NoResidency`; ask how it ended after its status is taken, and the killed
/// one's account has no signal.
#[test]
fn a_further_model_that_does_not_stand_refuses_the_load_by_name() {
    let cannot = LifecycleRefusal::DeviceCannotAdmit;
    for (artifact, step, reason, said) in [
        (
            "refuses-admit",
            "not admitted",
            LifecycleRefusal::OrganRefused {
                organ: weaver_types::RefusingOrgan::Spu,
                reason: Box::new(cannot.clone()),
            },
            true,
        ),
        ("refuses-open", "its session did not open", cannot, false),
        (
            "exec-failed",
            "not admitted",
            LifecycleRefusal::BindFailed,
            false,
        ),
        (
            "killed-at-admit",
            "not admitted",
            LifecycleRefusal::NoResidency,
            false,
        ),
    ] {
        let mut loaded = load(Loading {
            consults: &[("a", "first", 1), ("b", artifact, 2), ("c", "third", 3)],
            ..Loading::default()
        });
        assert_eq!(
            loaded.refusal,
            LifecycleRefusal::ConsultRefused {
                name: "b".into(),
                reason: Box::new(reason.clone()),
            },
            "{artifact}"
        );
        assert!(!loaded.before_load);
        assert!(
            loaded.walk().iter().all(|line| !line.ends_with("third")),
            "{artifact}"
        );
        loaded.assert_gone(artifact);
        assert_eq!(loaded.run().consults.len(), 1, "{artifact}");
        leave(loaded.run(), None, true).expect("the rollback");
        for process in ["first", "decoder"] {
            loaded.assert_gone(process);
        }
        let mut wanted = serde_json::json!({
            "organ": "consult",
            "name": "b",
            "death": format!("{step}: {}", serde_json::to_string(&reason).unwrap()),
        });
        if said {
            wanted["last_word"] = serde_json::json!({"said": artifact});
        }
        if artifact == "killed-at-admit" {
            wanted["signal"] = "SIGTERM".into();
        }
        if artifact == "exec-failed" {
            wanted["exit_status"] = 127.into();
        }
        assert_eq!(loaded.faults(), [wanted], "{artifact}");
    }
}

/// **A release that is not confirmed goes on**: a channel lost in it writes
/// the decoder's fault under the further model's name, and an answer that does
/// not come by the shared deadline ends with the process killed. The record's
/// `spu` release stays the decoder's. Perturbations: author no fault in the
/// shared release; stop at the unconfirmed one; reap with no deadline, and the
/// silent one holds the leave for its sleep.
#[test]
fn a_further_models_release_that_is_not_confirmed_goes_on() {
    let mut loaded = load(Loading {
        consults: &[("a", "first", 1), ("b", "lost-at-release", 2)],
        ..Loading::default()
    });
    leave(loaded.run(), None, false).expect("the leave goes on");
    for process in ["first", "lost-at-release", "decoder"] {
        loaded.assert_gone(process);
    }
    assert!(loaded.walk().contains(&"release first".to_string()));
    let events = loaded.events();
    let unload = events.iter().find(|e| e["kind"] == "unload").unwrap();
    assert_eq!(unload["payload"]["release"]["spu"], "confirmed");
    assert_eq!(
        loaded.faults(),
        [serde_json::json!({
            "organ": "consult",
            "name": "b",
            "death": "its channel was lost in the release",
            "signal": "SIGTERM",
        })]
    );

    let mut loaded = load(Loading {
        consults: &[("a", "mute-at-release", 1)],
        ..Loading::default()
    });
    let asked = std::time::Instant::now();
    let deadline = asked + std::time::Duration::from_secs(2);
    let _ = leave_after(loaded.run(), None, true, None, None, Some(deadline));
    assert!(asked.elapsed() < std::time::Duration::from_secs(30));
    for process in ["mute-at-release", "decoder"] {
        loaded.assert_gone(process);
    }
}

/// **The service's end names a further model's last word** under `consults`,
/// by name, only where one spoke. Perturbation: leave the map out of the
/// unwind's words.
#[test]
fn the_services_end_names_the_further_models_last_words() {
    let mut loaded = load(Loading {
        consults: &[("a", "first", 1), ("b", "talks", 2)],
        ..Loading::default()
    });
    let run = loaded.run.take().unwrap();
    loaded.coordinator.state = ChannelState::Entered(run);
    loaded.coordinator.unwind_if_entered(
        weaver_types::FaultCase::OrganDeathObserved,
        &ChannelFault::Closed,
    );
    for process in ["first", "talks", "decoder"] {
        loaded.assert_gone(process);
    }
    let faults = loaded
        .events()
        .into_iter()
        .filter(|event| event["kind"] == "fault")
        .collect::<Vec<_>>();
    assert_eq!(
        faults[0]["payload"]["account"]["last_word"],
        serde_json::json!({"consults": {"b": {"said": "talks"}}})
    );
}

/// **A replay, and a run that plays on, take no further model**: refused
/// before the load, naming the member, with nothing forked and the stream
/// clean. Perturbations: drop the call; test for the diagnostic binding alone,
/// and the second row goes on.
#[test]
fn a_replay_or_a_run_that_plays_on_takes_no_further_model() {
    for (row, diagnostic, plays_on) in [("diagnostic", true, false), ("plays on", false, true)] {
        let mut loaded = load(Loading {
            consults: &[("a", "first", 1)],
            diagnostic,
            plays_on,
            ..Loading::default()
        });
        assert!(loaded.before_load, "{row}: {:?}", loaded.refusal);
        assert_eq!(
            loaded.refusal,
            LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName("spu-instruction.consults".into())),
            },
            "{row}"
        );
        assert_eq!(loaded.log(), Vec::<serde_json::Value>::new(), "{row}");
        assert_eq!(loaded.events(), Vec::<serde_json::Value>::new(), "{row}");
    }
}

/// **A load that names no further model is what it was**: the decoder's admit
/// is the instruction less the sampling names with no `consults` key, no other
/// process is started, and no fault is written. Perturbation: write the key
/// where the table is empty, or stand a model nobody named.
#[test]
fn a_load_that_names_no_further_model_is_as_it_was() {
    let mut loaded = load(Loading::default());
    assert_eq!(loaded.walk(), ["admit decoder", "open decoder"]);
    assert_eq!(
        loaded.log()[0]["instruction"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["decoder"]
    );
    assert!(loaded.run().consults.is_empty());
    let stood = loaded.walk().len();
    leave(loaded.run(), None, false).expect("the leave runs whole");
    assert_eq!(
        loaded.walk()[stood..],
        ["decode-closed decoder", "release decoder"]
    );
    assert_eq!(loaded.faults(), Vec::<serde_json::Value>::new());
}
