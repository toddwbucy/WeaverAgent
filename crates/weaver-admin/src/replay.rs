//! **`replay`: a finished run generated again from a page**
//! (`weaver-admin-Spec` section 4.2, `weaver-admin-operator-contract` section
//! 8.21): the stream read from standard input and judged whole before a lock
//! is taken, then one diagnostic run that is fed from it.
//!
//! **Nothing the input holds becomes a path or an argument.** The names it
//! carries are compared, written on the trace and in `admin.log`, and handed
//! to the worker in a sealed memfd beside the stream's own bytes.
//!
//! **The run leaves the agent as it was**: no save point is taken or
//! published, no changes land, and neither the clean-unload marker nor
//! `conversations` is written. A replay alone stands no state member. One that
//! plays on (`go_on`) is a serving run over the save point that its source
//! opened on, and leaves as little.

use std::io::{BufRead, Read};
use std::path::Path;

use weaver_types::replay_stream::{
    EnterGoOn, EnterReplay, EnterState, PLAY_ON_SUFFIX, REPLAY_STREAM_BOUND, ReplayGoOn,
    ReplayLine, StreamFault, TOOLS_OFF, read_replay_stream, read_state_stream,
};
use weaver_types::{AgentName, EnterBinding, LifecycleAnswer, LifecycleRefusal, ReplayInput};

use crate::loop_folder::{self, FRAME_LINE_BOUND};
use crate::{ServiceConfig, Standing, inventory, save_points};

/// The most bytes of one frame (`weaver-admin-operator-contract` section 8.20).
const FRAME_BOUND: u64 = 262_144;
/// The longest the input may stand still before its next byte, and the longest
/// it may take whole, from the start (Spec section 4.2). Past either, `frame`.
pub(crate) const STILL_BOUND: std::time::Duration = std::time::Duration::from_secs(60);
pub(crate) const INPUT_BOUND: std::time::Duration = std::time::Duration::from_secs(180);
/// What a run's name ends in where the run is a replay alone.
const RUN_SUFFIX: &str = "-replay";
/// What stands in a run's name beside the agent's and the suffix: the
/// instant's 24 bytes, the random part's 16 and two hyphens.
const RUN_REST: usize = 24 + 16 + 2;

/// **A replay whose input judged whole**: its first line, the stream's bytes
/// and what the declaration is held to.
#[derive(Debug)]
pub(crate) struct Replay {
    pub line: ReplayLine,
    /// The stream's bytes, and the state's after them where it plays on.
    pub bytes: Vec<u8>,
    pub turns: u64,
    pub go_on: Option<PlayOn>,
    models: Vec<String>,
    capacities: Vec<u64>,
}

/// **What playing on adds**, judged: the ask's member, the state's stream,
/// none where a fork's tables come from the member that runs, and the digest
/// of the stream that is fed.
#[derive(Debug)]
pub(crate) struct PlayOn {
    asked: ReplayGoOn,
    state: Option<EnterState>,
    fed: String,
}

fn refused(cause: ReplayInput) -> LifecycleRefusal {
    LifecycleRefusal::ReplayRefused {
        cause,
        recorded: None,
        declared: None,
    }
}

/// A refusal with its reason said on standard error.
fn refused_saying(cause: ReplayInput, why: &str) -> LifecycleRefusal {
    diag!("weaver-admin: replay: {why}");
    refused(cause)
}

/// **The input read to its end and judged** (Spec section 4.2, step 1), the
/// first fault being the answer. **A refusal is answered only after the
/// input's end**, or its bounds, so whoever writes the frames writes them all
/// and then reads why. An input past a bound already is not read again, since
/// that read would wait a whole bound more.
pub(crate) fn read(input: impl Read) -> Result<Replay, LifecycleRefusal> {
    read_for(input, ReplayGoOn::read)
}

/// **`fork`'s**, which always plays on and may take the state from the member
/// that runs (Spec section 4.3).
pub(crate) fn read_fork(input: impl Read) -> Result<Replay, LifecycleRefusal> {
    read_for(input, |line| ReplayGoOn::read_fork(line).map(Some))
}

/// What `admin.log` says of an input: its digest and its size.
pub(crate) type Laid = Option<(String, u64)>;

/// How an ask's `go_on` is judged.
type JudgeGoOn = fn(&ReplayLine) -> Result<Option<ReplayGoOn>, String>;

fn read_for(input: impl Read, judge: JudgeGoOn) -> Result<Replay, LifecycleRefusal> {
    /// The input, and whether a read of it failed.
    struct Watched<R> {
        input: R,
        failed: bool,
    }
    impl<R: Read> Read for Watched<R> {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            let read = self.input.read(to);
            self.failed |= read
                .as_ref()
                .is_err_and(|why| why.kind() != std::io::ErrorKind::Interrupted);
            read
        }
    }
    let mut input = Watched {
        input,
        failed: false,
    };
    let judged = read_judged(&mut input, judge);
    if judged.is_err() && !input.failed {
        let most = REPLAY_STREAM_BOUND + FRAME_LINE_BOUND * 257;
        let _ = std::io::copy(&mut input.take(most), &mut std::io::sink());
    }
    judged
}

fn read_judged(input: &mut impl Read, judge: JudgeGoOn) -> Result<Replay, LifecycleRefusal> {
    // A buffer of one byte, so a line's read takes nothing of the bytes after
    // it, as `loop_folder`'s frames are read.
    let mut reader = std::io::BufReader::with_capacity(1, input);
    let first = read_line(&mut reader)?;
    let Some(first) = first else {
        return Err(refused_saying(
            ReplayInput::Input,
            "the first line passes 4096 bytes",
        ));
    };
    let line = std::str::from_utf8(&first)
        .map_err(|_| "the first line is not UTF-8".to_string())
        .and_then(ReplayLine::read)
        .map_err(|why| refused_saying(ReplayInput::Input, &format!("the first line: {why}")))?;
    let go_on = judge(&line).map_err(|why| refused_saying(ReplayInput::GoOn, &why))?;
    let cut = |what: &str| refused_saying(ReplayInput::Frame, what);
    let mut bytes = Vec::new();
    for n in 1..=line.frames {
        let said = read_line(&mut reader)?
            .ok_or_else(|| cut(&format!("frame {n}'s line passes 4096 bytes")))?;
        let left = line.bytes - bytes.len() as u64;
        let ending = format!("\",\"frame\":{n}}}");
        let (length, sha256) =
            loop_folder::frame_line_ending(&said, FRAME_BOUND.min(left), ending.as_bytes())
                .ok_or_else(|| cut(&format!("frame {n}'s line is not of its form")))?;
        let from = bytes.len();
        (&mut reader)
            .take(length)
            .read_to_end(&mut bytes)
            .map_err(|why| cut(&format!("frame {n} does not read ({why})")))?;
        if (bytes.len() - from) as u64 != length {
            return Err(cut(&format!("the input ends inside frame {n}")));
        }
        if loop_folder::hex_digest(&bytes[from..]) != sha256 {
            return Err(refused_saying(
                ReplayInput::Digest,
                &format!("frame {n} does not digest to its line's sha256"),
            ));
        }
    }
    if bytes.len() as u64 != line.bytes {
        return Err(cut("the frames hold fewer bytes than the first line names"));
    }
    match reader.read(&mut [0u8; 1]) {
        Ok(0) => {}
        Ok(_) => return Err(cut("bytes follow the last frame")),
        Err(why) => return Err(cut(&format!("the input's end does not come ({why})"))),
    }
    if loop_folder::hex_digest(&bytes) != line.sha256 {
        return Err(refused_saying(
            ReplayInput::Digest,
            "the frames do not digest to the first line's sha256",
        ));
    }
    let judged = |fault| match fault {
        StreamFault::Encoding => refused_saying(ReplayInput::Encoding, "a stream is not UTF-8"),
        StreamFault::Stream(why) => refused_saying(ReplayInput::Stream, &why),
    };
    // **The state's stream is the frames' last bytes**, as many as `go_on`
    // says, which it held below the whole's.
    let of_state = go_on
        .as_ref()
        .and_then(|asked| asked.state.lines())
        .map_or(0, |named| named.bytes) as usize;
    let (fed, state) = bytes.split_at(bytes.len() - of_state);
    let go_on = go_on
        .map(|asked| {
            let state = match asked.state.lines() {
                None => None,
                Some(named) if loop_folder::hex_digest(state) != named.sha256 => {
                    return Err(refused_saying(
                        ReplayInput::Digest,
                        "the state's stream does not digest to go_on's sha256",
                    ));
                }
                Some(_) => Some(read_state_stream(state, &line.source).map_err(judged)?),
            };
            Ok(PlayOn {
                state,
                fed: loop_folder::hex_digest(fed),
                asked,
            })
        })
        .transpose()?;
    let stream = read_replay_stream(fed, &line.session, &line.source).map_err(judged)?;
    Ok(Replay {
        turns: stream.turns,
        go_on,
        models: stream.models.into_iter().collect(),
        capacities: stream.capacities.into_iter().collect(),
        line,
        bytes,
    })
}

/// One line without its newline, `None` where it passes its bound. An input
/// that ends or stands still inside it is `frame`.
fn read_line(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>, LifecycleRefusal> {
    let mut line = Vec::new();
    reader
        .take(FRAME_LINE_BOUND)
        .read_until(b'\n', &mut line)
        .map_err(|why| {
            refused_saying(ReplayInput::Frame, &format!("a line does not read ({why})"))
        })?;
    if line.pop_if(|last| *last == b'\n').is_some() {
        return Ok(Some(line));
    }
    if line.len() as u64 == FRAME_LINE_BOUND {
        return Ok(None);
    }
    Err(refused_saying(
        ReplayInput::Frame,
        "the input ends inside a line",
    ))
}

impl Replay {
    /// **The agent's inventory made a replay's** (Spec section 4.2, step 3):
    /// diagnostic whatever the declaration serves, under the session the
    /// stream stands under, with the ask's three switches in place of the
    /// declaration's. Nothing else of it moves: the model, the cards, the
    /// bounds and every folder are the declaration's and the root's.
    ///
    /// **One that plays on keeps the declaration's serving binding** and stands
    /// under the source's session, by which the agent's state is found.
    pub(crate) fn bind(&self, inventory: &mut inventory::Inventory) {
        let session = match &self.go_on {
            None => {
                inventory.binding = EnterBinding::Diagnostic;
                &self.line.session
            }
            Some(_) => &self.line.source.session,
        };
        inventory.config.session = weaver_types::SessionId(session.clone());
        let decoder = &mut inventory.config.spu_instruction.decoder;
        decoder.residual_readout_election = self.line.elect.readout;
        decoder.surprisal_election = self.line.elect.surprisal;
        decoder.field_election = self
            .line
            .elect
            .field
            .map(|depth| weaver_types::FieldElection { depth });
    }

    /// **The record held to the declaration** (step 3): the model's name and
    /// the context's size, the first that differs being the answer with both
    /// sides. A stream that names neither is the worker's to judge.
    ///
    /// The record names the file that was read, and a declaration may name the
    /// folder that holds it (`weaver-spu-Spec` section 3), so a file directly
    /// within the declared folder is the declared model's. Whether its bytes
    /// are the same ones is judged by their hash, by the worker.
    pub(crate) fn judge_declared(
        &self,
        config: &weaver_types::AgentConfig,
    ) -> Result<(), LifecycleRefusal> {
        let decoder = &config.spu_instruction.decoder;
        let differs = |cause, what: &str, recorded: String, declared: String| {
            diag!(
                "weaver-admin: replay: the record names {what} {recorded}, and the declaration {declared}"
            );
            Err(LifecycleRefusal::ReplayRefused {
                cause,
                recorded: Some(recorded),
                declared: Some(declared),
            })
        };
        let declared = &decoder.model_binding.artifact.0;
        let same = |recorded: &str| {
            let (recorded, declared) = (Path::new(recorded), Path::new(declared));
            recorded == declared || recorded.parent() == Some(declared)
        };
        if let Some(other) = self.models.iter().find(|model| !same(model)) {
            return differs(
                ReplayInput::Model,
                "the model",
                other.clone(),
                declared.clone(),
            );
        }
        let capacity = decoder.tunable_values.get("context-capacity").copied();
        if let Some(other) = self
            .capacities
            .iter()
            .find(|recorded| capacity != Some(**recorded as f64))
        {
            return differs(
                ReplayInput::Context,
                "a context of",
                other.to_string(),
                capacity.map_or_else(|| "none".to_string(), |declared| declared.to_string()),
            );
        }
        Ok(())
    }

    /// **What the declaration must hold for a playing on**: a serving binding,
    /// since the run opens the agent's gate. A replay alone asks nothing.
    pub(crate) fn judge_binding(
        &self,
        inventory: &inventory::Inventory,
    ) -> Result<(), LifecycleRefusal> {
        match inventory.binding {
            EnterBinding::Serving { .. } => Ok(()),
            _ if self.go_on.is_none() => Ok(()),
            _ => Err(refused_saying(
                ReplayInput::GoOn,
                "go_on: the declaration serves no gate, so nothing can be played on",
            )),
        }
    }

    /// **Tools are off in a playing on** (operator contract section 8.21.1),
    /// by the declaration's election taken away before a grant is made of it.
    /// The word is judged at the ask, so one that says otherwise never comes
    /// here.
    pub(crate) fn elect_tools(&self, config: &mut weaver_types::AgentConfig) {
        if self
            .go_on
            .as_ref()
            .is_some_and(|go_on| go_on.asked.tools == TOOLS_OFF)
        {
            config.tool_set.clear();
        }
    }

    /// **The save point a playing on stands over**, by the digest that the ask
    /// names, with the cut in its lineage. None is `NoSavePoint`, since the
    /// replay alone is still possible.
    pub(crate) fn select(
        &self,
        select: impl FnOnce(&str) -> Result<Option<save_points::Selected>, LifecycleRefusal>,
    ) -> Result<Option<save_points::Selected>, LifecycleRefusal> {
        let Some(go_on) = &self.go_on else {
            return Ok(None);
        };
        let Some(named) = go_on.asked.state.lines() else {
            return Err(refused_saying(
                ReplayInput::GoOn,
                "go_on: a load takes its state from no running member",
            ));
        };
        let digest = &named.save_point;
        let Some(mut selected) = select(digest)? else {
            diag!("weaver-admin: replay: no published save point has the digest {digest}");
            return Err(LifecycleRefusal::NoSavePoint);
        };
        self.branch(&mut selected.lineage);
        Ok(Some(selected))
    }

    /// The cut, in the lineage of what the tables are made from.
    pub(crate) fn branch(&self, lineage: &mut weaver_types::Lineage) {
        let source = &self.line.source;
        lineage.built_from = Some(weaver_types::Branch {
            parent: weaver_types::SessionId(source.session.clone()),
            run: weaver_types::RunId(source.run.clone()),
            through: source.through,
        });
    }

    /// The bytes of the state's stream, `None` where a fork's tables come from
    /// the member that runs.
    pub(crate) fn state_bytes(&self) -> Option<u64> {
        let state = self.go_on.as_ref()?.state.as_ref()?;
        Some(state.bytes)
    }

    /// The stream's digest and size, and the names it stands under, for
    /// `admin.log`.
    fn note(&self, config: &ServiceConfig, verb: &'static str, laid: &mut Laid) {
        *laid = Some((self.line.sha256.clone(), self.line.bytes));
        crate::record(
            config,
            verb,
            &format!(
                "judged the stream of {} as {}",
                serde_json::json!(self.line.source),
                serde_json::json!(self.line.session)
            ),
        );
    }

    /// **A run's name holds at most 128 bytes**, the agent's name among them.
    fn judge_name(&self, verb: &str, agent: &AgentName) -> Result<(), LifecycleRefusal> {
        let most =
            weaver_types::replay_stream::REPLAY_RUN_BOUND - RUN_REST - self.run_suffix().len();
        if agent.0.len() > most {
            diag!(
                "weaver-admin: {verb}: the agent's name is {} bytes, and the run's name has room for {most}",
                agent.0.len()
            );
            return Err(LifecycleRefusal::ConfigInvalid { field: None });
        }
        Ok(())
    }

    /// **What a verb judges of itself before it takes a lock**: its stream
    /// noted, and its run's name.
    pub(crate) fn admit(
        &self,
        config: &ServiceConfig,
        verb: &'static str,
        agent: &AgentName,
        laid: &mut Laid,
    ) -> Result<(), LifecycleRefusal> {
        self.note(config, verb, laid);
        self.judge_name(verb, agent)
    }

    /// What the run's name ends in, which every line of its trace carries.
    pub(crate) fn run_suffix(&self) -> &'static str {
        match self.go_on {
            None => RUN_SUFFIX,
            Some(_) => PLAY_ON_SUFFIX,
        }
    }

    /// The enter's member, which names what its memfd holds.
    pub(crate) fn named(&self) -> EnterReplay {
        let state = self
            .go_on
            .as_ref()
            .and_then(|go_on| go_on.state.as_ref())
            .map_or(0, |state| state.bytes);
        EnterReplay {
            source: self.line.source.clone(),
            turns: self.turns,
            bytes: self.line.bytes - state,
            sha256: match &self.go_on {
                None => self.line.sha256.clone(),
                Some(go_on) => go_on.fed.clone(),
            },
            go_on: self.go_on.as_ref().map(|go_on| EnterGoOn {
                change: go_on.asked.change.clone(),
                state: go_on.state.clone(),
            }),
        }
    }
}

/// **`replay`**, per Spec section 4.2. `laid` is set to the stream's digest
/// and size once it judged, for the `admin.log` line.
pub(crate) fn run(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl Read,
    laid: &mut Laid,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let replay = read(input)?;
    replay.admit(config, "replay", agent, laid)?;
    let _invocation = crate::start::take_invocation_lock(
        &config.run_directory(),
        crate::verb_table::HolderVerb::Replay,
    )?;
    let mut standing = Standing::default();
    let stood = crate::run_load_of(
        config,
        agent,
        &mut standing,
        crate::Stands::Replay(&replay),
        &mut None,
    )
    .and_then(|()| {
        standing
            .cgroup_run
            .clone()
            .ok_or(LifecycleRefusal::BoundaryUnverified)
    });
    match stood {
        Ok(run) => Ok(LifecycleAnswer::Replaying {
            run,
            session: match replay.go_on {
                None => replay.line.session,
                Some(_) => replay.line.source.session.clone(),
            },
            source: replay.line.source,
            turns: replay.turns,
        }),
        Err(refusal) => {
            let (account, contained) = crate::roll_back_as(config, "replay", &mut standing);
            if !account.is_empty() {
                crate::record(config, "replay", &format!("rolled back: {account}"));
            }
            Err(contained.err().unwrap_or(refusal))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
