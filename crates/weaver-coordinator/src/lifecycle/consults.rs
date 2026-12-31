//! The further models a declaration names, per `weaver-coordinator-Spec`
//! section 3: one SPU process for each, stood by a serving load and ended by
//! the unload. A loop asks one by its name, through [`crate::engine::Ports`].

use std::collections::BTreeMap;

use weaver_types::{
    ConsultInstruction, DecoderInstruction, LifecycleDirective, LifecycleRefusal, Opener,
    SessionId, SpuInstruction,
};

use super::{
    Run, SpuChannels, author_unstood_fault, classify_organ_death, exchange, fork_spu, hung_up,
    open_session, reap, release_channels, say_last_word,
};

/// One further model's SPU, standing.
pub(crate) struct ConsultArm {
    pub(crate) name: String,
    channels: SpuChannels,
    /// The last exchange opened on its channel, which numbers its own as the
    /// decoder's does.
    pub(super) ordinal: u64,
    /// The session's contexts, as its `Opened` answered them.
    pub(crate) contexts: crate::contexts::Contexts,
    pub(crate) generation_limit: u64,
    /// The six sampling defaults of its own tunable values.
    pub(crate) sampling: weaver_types::Sampling,
    /// Its process or its channel is gone, and its fault is on the record. It
    /// is asked nothing more.
    pub(crate) lost: bool,
}

impl ConsultArm {
    /// An arm with nobody at its far ends, for a test that asks it nothing.
    #[cfg(test)]
    pub(super) fn idle(name: &str) -> ConsultArm {
        let (lifecycle, _) = crate::OrganChannel::pair().expect("lifecycle pair");
        let (decode, _) = crate::channel::DecodeChannel::pair().expect("decode pair");
        ConsultArm {
            name: name.to_string(),
            channels: SpuChannels {
                lifecycle,
                decode,
                pid: nix::unistd::Pid::from_raw(i32::MAX),
                last_word: crate::spawn::LastWord::quiet(),
            },
            ordinal: 0,
            contexts: crate::contexts::Contexts::standing((0, 1)),
            generation_limit: 1,
            sampling: weaver_types::Sampling {
                temperature: 0.0,
                top_k: 0,
                top_p: 1.0,
                repetition_penalty: 1.0,
                repetition_window: 0,
                seed: 0,
            },
            lost: false,
        }
    }

    pub(crate) fn pid(&self) -> nix::unistd::Pid {
        self.channels.pid
    }

    pub(crate) fn decode(&self) -> &crate::channel::DecodeChannel {
        &self.channels.decode
    }

    /// What its process last said, where it said anything.
    pub(crate) fn last_word(&self) -> Option<String> {
        self.channels.last_word.take()
    }
}

/// Why a further model did not stand: the step, the refusal the decoder gives
/// for the same failure, and what is known of the process: how it ended, where
/// its channel closed, and its last word where it spoke one.
struct Unstood {
    step: &'static str,
    reason: LifecycleRefusal,
    process: serde_json::Value,
}

/// **A replay, and a run that plays on, take no further model**: nothing
/// replays an agent that has one. Refused before the load.
pub(super) fn refused(
    payload: &weaver_types::EnterPayload,
    plays_on: bool,
) -> Option<LifecycleRefusal> {
    let replayed = plays_on || matches!(payload.binding, weaver_types::EnterBinding::Diagnostic);
    let named = payload
        .spu_instruction
        .as_ref()
        .is_some_and(|instruction| !instruction.consults.is_empty());
    (replayed && named).then(not_replayed)
}

/// The refusal that names the declaration's further models.
pub(super) fn not_replayed() -> LifecycleRefusal {
    LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName("spu-instruction.consults".into())),
    }
}

/// **Stands the further models in the order of their names**, each one whole
/// before the next begins, since the next one's room is judged by what the
/// driver then says is free. The first that does not stand refuses the load,
/// its fault authored first, and those before it stay for the rollback.
///
/// # Safety
///
/// The calling thread's lifetime is the worker's, as [`fork_spu`] asks.
pub(super) unsafe fn stand(
    run: &mut Run,
    binary: &std::path::Path,
    arguments: &[String],
    consults: &BTreeMap<String, ConsultInstruction>,
) -> Result<(), LifecycleRefusal> {
    for (name, consult) in consults {
        // SAFETY: the caller's contract.
        match unsafe { stand_one(binary, arguments, &run.session, name, consult) } {
            Ok(arm) => run.consults.push(arm),
            Err(unstood) => {
                let Unstood {
                    step,
                    reason,
                    process: mut account,
                } = *unstood;
                account["organ"] = "consult".into();
                account["name"] = name.as_str().into();
                account["death"] = format!("{step}: {}", word(&reason)).into();
                author_unstood_fault(run, &account);
                return Err(LifecycleRefusal::ConsultRefused {
                    name: name.clone(),
                    reason: Box::new(reason),
                });
            }
        }
    }
    Ok(())
}

/// A refusal as it reads on the wire, for the fault's account.
fn word(refusal: &LifecycleRefusal) -> String {
    serde_json::to_string(refusal).unwrap_or_default()
}

/// One further model's SPU, forked, admitted and its session opened, as the
/// decoder's is. It opens on no message and asks no column.
///
/// # Safety
///
/// As [`stand`].
unsafe fn stand_one(
    binary: &std::path::Path,
    arguments: &[String],
    session: &SessionId,
    name: &str,
    consult: &ConsultInstruction,
) -> Result<ConsultArm, Box<Unstood>> {
    let unstood = |step, reason, process| {
        Box::new(Unstood {
            step,
            reason,
            process,
        })
    };
    let unstarted = |reason| unstood("not started", reason, serde_json::json!({}));
    let decoder = DecoderInstruction {
        model_binding: consult.model_binding.clone(),
        residual_readout_election: false,
        field_election: None,
        surprisal_election: false,
        column_permission: false,
        refeed_permission: false,
        tunable_values: consult.tunable_values.clone(),
    };
    let sampling = decoder
        .sampling_defaults()
        .map_err(|field| unstarted(LifecycleRefusal::ConfigInvalid { field: Some(field) }))?;
    // SAFETY: the caller's contract.
    let channels = unsafe { fork_spu(binary, arguments, &consult.model_binding.devices) }
        .map_err(unstarted)?;
    let ordinal = 1;
    let admitted = exchange(
        &channels.lifecycle,
        Opener::Coordinator,
        ordinal,
        weaver_types::RefusingOrgan::Spu,
        LifecycleDirective::Admit {
            instruction: SpuInstruction {
                decoder: decoder.without_sampling_defaults(),
                classify: None,
                consults: BTreeMap::new(),
            },
        },
    );
    if let Err(refusal) = admitted {
        // Asked before the reading below reaps it.
        let ended = how_it_ended(&channels);
        let reason = match refusal {
            LifecycleRefusal::NoResidency => {
                classify_organ_death(channels.pid).unwrap_or(LifecycleRefusal::NoResidency)
            }
            other => other,
        };
        return Err(unstood("not admitted", reason, end(channels, ended)));
    }
    match open_session(&channels.decode, session.clone(), Vec::new(), false) {
        Ok((generation_limit, contexts)) => Ok(ConsultArm {
            name: name.to_string(),
            channels,
            ordinal,
            contexts,
            generation_limit,
            sampling,
            lost: false,
        }),
        Err(reason) => {
            let ended = how_it_ended(&channels);
            Err(unstood(
                "its session did not open",
                reason,
                end(channels, ended),
            ))
        }
    }
}

/// How a process that did not stand ended by itself, where its channel closed.
fn how_it_ended(channels: &SpuChannels) -> serde_json::Value {
    use std::os::fd::AsFd;
    let mut account = serde_json::json!({});
    if hung_up(channels.lifecycle.as_fd()) {
        crate::ending::tell(&mut account, channels.pid);
    }
    account
}

/// Ends a process that did not stand, and adds its last word to `account`.
fn end(channels: SpuChannels, mut account: serde_json::Value) -> serde_json::Value {
    use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
    let SpuChannels {
        lifecycle,
        decode,
        pid,
        last_word,
    } = channels;
    drop(decode);
    drop(lifecycle);
    // The death's reading may have reaped it already, so only a process that
    // still runs is killed.
    if matches!(
        waitpid(pid, Some(WaitPidFlag::WNOHANG)),
        Ok(WaitStatus::StillAlive)
    ) {
        let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL);
        reap(pid);
    }
    say_last_word(&mut account, last_word.take());
    account
}

/// **Releases the further models in the reverse of their order**, each as the
/// decoder is released, under the leave's shared deadline. A release that is
/// not confirmed goes on.
pub(super) fn release(run: &mut Run, serving: bool, shared: Option<std::time::Instant>) {
    while let Some(arm) = run.consults.pop() {
        let lost = serde_json::json!({
            "organ": "consult",
            "name": arm.name,
            "death": "its channel was lost in the release",
        });
        // One that was lost in a pass has had its fault.
        let faults = serving && !arm.lost;
        release_channels(run, arm.channels, arm.ordinal + 1, lost, faults, shared);
    }
}

/// The last words of the further models that spoke one, by name, for the
/// account of the service's end.
pub(super) fn last_words(run: &Run) -> Option<serde_json::Value> {
    let words: serde_json::Map<String, serde_json::Value> = run
        .consults
        .iter()
        .filter_map(|arm| {
            let line = arm.channels.last_word.take()?;
            let value = serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
            Some((arm.name.clone(), value))
        })
        .collect();
    (!words.is_empty()).then_some(serde_json::Value::Object(words))
}
