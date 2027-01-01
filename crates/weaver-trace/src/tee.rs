//! conforms: trace-tee-selects-never-computes
//! conforms: trace-tee-envelope-not-electable
//! conforms: trace-tee-projection-verbatim
//! conforms: trace-tee-no-turn-backpressure
//!
//! The tee, per `weaver-trace-PRD` section 11 and its representation in
//! `weaver-trace-Spec` section 11: the distillation surface over the canonical
//! event stream. The mechanism is this crate's because what is tee'd is this
//! crate's own rendering, and the harness applies it as the one party that
//! writes. The tee selects and never computes, per the three-way division of
//! `weaver-state-PRD` section 2: the envelope always rides, the election
//! ranges over payload key paths alone, and an event the election does not
//! match costs nothing.

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::net::UnixStream;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// The election, as `weaver-coordinator-state-contract` defines the term: the
/// elected kinds and their payload key paths, fixed at load. The default is
/// the envelope of every kind and nothing more, per `weaver-trace-PRD`
/// section 11, so a deployment that elects nothing still holds the session's
/// shape and pays for no payload it never asked to keep.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Election {
    /// Every kind crosses with its envelope. When false, only the kinds
    /// named in `keys` cross at all, and the kinds `carried` names.
    pub all_kinds: bool,
    /// Payload key paths per kind, each path dotted from the payload root,
    /// on top of the envelope. An entry with no paths is a meaningful
    /// election: presence itself is state.
    pub keys: Vec<ElectedKind>,
    /// **What the operator's rules read**, apart from `keys`
    /// (`weaver-trace-Spec` section 11, `state-management-spec-16` TF-CARRY):
    /// each rule's kind with every payload path its conditions and copies
    /// name, resolved by admin beside `keys`, which it leaves as the operator
    /// elected. A line of a carried kind crosses with these paths' pairs in
    /// the frame's own `carried` member, under [`CARRY_FRAME_BOUND`].
    pub carried: Vec<ElectedKind>,
}

/// One kind's election: the kind as the canonical form spells it, and the
/// payload key paths elected for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ElectedKind {
    pub kind: String,
    pub paths: Vec<String>,
}

impl Default for Election {
    fn default() -> Self {
        Election {
            all_kinds: true,
            keys: Vec::new(),
            carried: Vec::new(),
        }
    }
}

/// **The bound on one frame's carried pairs**, 131,072 bytes
/// (`weaver-trace-Spec` section 11, `state-management-spec-16` TF-BOUND): a
/// carried pair whose addition would take the frame's carried pairs past it
/// is left out and named in the frame's `elided`. A pair is measured as the
/// frame renders it: its key's JSON spelling, the colon, the value's raw
/// spelling and one comma.
pub const CARRY_FRAME_BOUND: usize = 131_072;

/// **The bound on a frame the rules add to**, 204,800 bytes with its newline
/// (`weaver-trace-Spec` section 11, `state-management-spec-16` TF-BOUND): a
/// carried pair also stands only where the whole frame, the envelope, the
/// elected pairs, the carried ones and every name left out, stays within it.
/// It is under the 212,992 bytes of the tee socket's default send buffer,
/// into which one nonblocking write goes whole where nothing large is unread.
/// It is the sum of three numbers, so none of them moves alone: the carried
/// pairs' [`CARRY_FRAME_BOUND`], [`CARRY_NAMES_BOUND`], and the envelope and
/// elected pairs up to 65,536 bytes that cost a rule none of its room.
pub const CARRYING_FRAME_BOUND: usize = 204_800;
const _: () = assert!(CARRYING_FRAME_BOUND == CARRY_FRAME_BOUND + CARRY_NAMES_BOUND + 65_536);

/// **The most the names of the carried paths take**, 8,192 bytes with the
/// members that hold them: a path stands in the election's own rendering,
/// which `weaver-types`' `SCHEMA_ELECTION_BOUND` bounds. This crate links no
/// floor crate, so the number is written here and the harness, which links
/// both, pins the two equal at compile time.
pub const CARRY_NAMES_BOUND: usize = 8_192;

/// **The most a frame's envelope and elected pairs take where the rules add
/// anything to it**, 196,608 bytes with the newline, the frame's bound less the
/// names': past it the frame is the election's own to the byte, so no rule tips
/// a frame that the election alone would send. The state member tells such a
/// frame by its length, by `weaver-types`' constant of the same name, which the
/// harness pins to this one.
pub const CARRYING_ELECTED_BOUND: usize = 196_608;
const _: () = assert!(CARRYING_ELECTED_BOUND == CARRYING_FRAME_BOUND - CARRY_NAMES_BOUND);

/// What the members `carried` and `elided` take beside their entries, each
/// entry counted with a comma: `,"carried":{}` and `,"elided":[]`.
const CARRYING_MEMBERS: usize = 13 + 12;

/// **The bound on one carried pair**, 61,440 bytes of its value's raw
/// spelling (`weaver-trace-Spec` section 11): the bound a `state.write`
/// value holds, so a pair past it could fill no row, and it is left out and
/// named in `elided`. The crate's own, since the Spec names the number and
/// no constant.
const CARRY_PAIR_BOUND: usize = crate::event::STATE_WRITE_VALUE_BOUND;

/// **The laid schema the opener carries** (`weaver-trace-Spec` section 11):
/// the file's bytes, UTF-8 by the schema grammar, and their sha256 hex as the
/// enter named it. The harness parses nothing in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LaidSchema {
    pub sha256: String,
    pub bytes: String,
}

/// **What the opener asks of the member's changes file**
/// (`weaver-coordinator-state-contract` section 2, `weaver-state-Spec` section
/// 3.1): `land`, whether to land what the last run did not save, and `keep`,
/// whether to write this run's changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub land: bool,
    pub keep: bool,
}

/// **The opener's send timeout** (`weaver-trace-Spec` section 11): the opener
/// is sent blocking under it, before the channel turns nonblocking. It bounds
/// each wait for room in the member's buffer, not the whole send.
pub const OPENER_SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(test)]
thread_local! {
    /// A test's shorter send timeout, so the stalled peer's case does not
    /// wait out the Spec's 10 seconds. Read on the opening thread.
    pub(crate) static OPENER_SEND_TIMEOUT_IN_TEST: std::cell::Cell<Option<std::time::Duration>> =
        const { std::cell::Cell::new(None) };
}

fn opener_send_timeout() -> std::time::Duration {
    #[cfg(test)]
    if let Some(timeout) = OPENER_SEND_TIMEOUT_IN_TEST.with(std::cell::Cell::get) {
        return timeout;
    }
    OPENER_SEND_TIMEOUT
}

/// The seam's opener frame, sent whole at every standing of the channel and
/// never per event, per the contract's ingest clause: the custodian builds
/// its indexes from it before the first distillate.
///
/// **It carries the session beside the election** as of 2026-08-20, both
/// being facts the load declared and neither changing while the channel
/// stands. The custodian bounds every answer to the session named here, so
/// a store file holding more than one session answers within the running
/// one, per `weaver-state-Spec` section 4.
///
/// **It carries the laid schema where the enter carried one**
/// (`weaver-trace-Spec` section 11): `schema`, an object holding exactly
/// `sha256` and `bytes`, the bytes one JSON string. Absent otherwise.
pub fn opener(session: &str, election: &Election, schema: Option<&LaidSchema>) -> String {
    opener_over(session, election, schema, None)
}

/// [`opener`] with `changes`, which a load's opener names and no other does.
fn opener_over(
    session: &str,
    election: &Election,
    schema: Option<&LaidSchema>,
    changes: Option<Changes>,
) -> String {
    #[derive(Serialize)]
    struct Opener<'a> {
        session: &'a str,
        election: &'a Election,
        #[serde(skip_serializing_if = "Option::is_none")]
        schema: Option<&'a LaidSchema>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changes: Option<Changes>,
    }
    let mut frame = serde_json::to_string(&Opener {
        session,
        election,
        schema,
        changes,
    })
    .expect("the election renders");
    frame.push('\n');
    frame
}

/// The canonical line's face as the tee reads it: the envelope's five by
/// name, and the payload untouched as raw text so what crosses is the value
/// the canonical JSON held, never a re-rendering of it.
#[derive(Deserialize)]
struct CanonicalLine<'a> {
    /// `Cow` rather than `&str` for the identity strings, because a borrowed
    /// deserialization refuses any JSON string carrying an escape and the
    /// session's spelling is the operator's to choose.
    #[serde(borrow)]
    session: std::borrow::Cow<'a, str>,
    #[serde(borrow)]
    run: std::borrow::Cow<'a, str>,
    #[serde(borrow)]
    turn: Option<std::borrow::Cow<'a, str>>,
    kind: &'a str,
    /// A string, because the canonical form spells it as one, per
    /// `weaver-trace-Spec`: the envelope crosses as the record spelled it
    /// and the custodian converts at its own landing.
    sequence: &'a str,
    #[serde(borrow)]
    payload: Option<&'a RawValue>,
}

/// The distillate frame, per the contract: the envelope whole, the elected
/// pairs beside it, each value spelled as the canonical JSON spelled it.
///
/// **A line of a carried kind holds two members more** (`weaver-trace-Spec`
/// section 11): `carried`, the pairs the operator's rules read and the
/// election did not name, and `elided`, each carried path left out for its
/// size. Each is absent where it holds nothing, so a frame no rule reads is
/// the frame it was. [`carry`] writes both after these two.
#[derive(Serialize)]
struct Frame<'a> {
    envelope: FrameEnvelope<'a>,
    pairs: &'a BTreeMap<std::borrow::Cow<'a, str>, &'a RawValue>,
}

#[derive(Serialize)]
struct FrameEnvelope<'a> {
    session: &'a str,
    run: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    turn: Option<&'a str>,
    kind: &'a str,
    sequence: &'a str,
}

/// Distill one canonical line under the election. Selection only: `None`
/// means the election did not match and the event costs nothing, the trace
/// remaining complete regardless because the tee reads the stream and never
/// thins it. A line this crate rendered always parses, so a parse failure
/// here is unreachable in custody and answered by not distilling.
pub fn distill(line: &str, election: &Election) -> Option<String> {
    let event: CanonicalLine = serde_json::from_str(line).ok()?;
    // **The save-point kind never crosses the tee, whatever the election**,
    // per `weaver-trace-PRD` section 3 on the operator's ruling of 2026-10-02
    // on #58: it is provenance about the holdings, authored after the
    // holdings it names were taken, so a save point could never hold its own
    // event and a rebuild that landed it would hold what no restore holds.
    if event.kind == "save_point" {
        return None;
    }
    // **An admin act never crosses either**, per `weaver-trace-Spec` sections
    // 3 and 11 on the operator's word of 2026-12-11: it is admin's record of
    // the agent, which the agent's loop must never read back through a
    // holding, so no election reaches it, `all_kinds` included.
    if event.kind == "admin.act" {
        return None;
    }
    // **Nor the list of the files a call changed**, per `weaver-trace-Spec`
    // section 3: it is for the trace alone, and no election carries it to
    // state (`weaver-gate-shell-con-contract` section 3).
    if event.kind == "tool.files" {
        return None;
    }
    // **What the operator's rules read of this kind** (section 11): a line of
    // a carried kind crosses whatever `all_kinds` and `keys` say, since a rule
    // runs on every line of its kind the recorder accepted.
    let carried_paths = election
        .carried
        .iter()
        .find(|entry| entry.kind == event.kind);
    // **`turn.path` and `match` cross as their envelopes only** (section
    // 11): no election carries a member of their payloads, paths named for
    // the kind included, in `keys` and in `carried` alike.
    let envelope_only = event.kind == "turn.path" || event.kind == "match";
    let mut pairs: BTreeMap<std::borrow::Cow<'_, str>, &RawValue> = BTreeMap::new();
    // **A turnless `message.system` line distills whole under every
    // election**, per `weaver-trace-Spec` section 11 as of 2026-09-04: the
    // seated identity prefix is the session's first holding and the store
    // its custodian, so it crosses before the election is consulted, one
    // pair per top-level payload member, the value that member's canonical
    // JSON, and the election's paths for the kind add nothing to it. **A
    // `message.restored` line does too**, as of 2026-09-26 (#697): it is the
    // conversation a branch's run opened under, and a restore from that
    // branch rebuilds it from what custody holds, so no election may thin it.
    // **A `state.write` line does too**, as of the loop contract's version 3
    // (`weaver-trace-Spec` section 11): it is a value a loop put into state,
    // and reaching the store is its whole point, so its `key` and `value`
    // cross whatever the operator elected. **So do `state.clear`,
    // `state.append`, `state.change`, `state.remove` and
    // `conversation.set`** (`weaver-trace-Spec` section
    // 11): each is a change of state, which the store's event rows must hold
    // whatever the operator elected.
    if (event.kind == "message.system" && event.turn.is_none())
        || event.kind == "message.restored"
        || event.kind == "state.write"
        || event.kind == "state.clear"
        || event.kind == "state.append"
        || event.kind == "state.change"
        || event.kind == "state.remove"
        || event.kind == "conversation.set"
    {
        if let Some(payload) = event.payload {
            let members: BTreeMap<std::borrow::Cow<'_, str>, &RawValue> =
                serde_json::from_str(payload.get()).ok()?;
            pairs = members;
        }
    } else {
        // **A `turn.started` carries its `source`, `loop` and `conversation`
        // under every election** (section 11): the three cross as pairs before
        // the election is consulted, wherever they stand, so the store's
        // `turn` table never depends on the election. One that holds none of
        // them crosses by the election alone, as before.
        let mut keyed = false;
        if event.kind == "turn.started"
            && let Some(payload) = event.payload
        {
            for member in ["source", "loop", "conversation"] {
                if let Some(value) = value_at(payload, member) {
                    pairs.insert(std::borrow::Cow::Borrowed(member), value);
                    keyed = true;
                }
            }
        }
        let elected = election.keys.iter().find(|entry| entry.kind == event.kind);
        if !election.all_kinds && elected.is_none() && !keyed && carried_paths.is_none() {
            return None;
        }
        if let (Some(entry), Some(payload), false) = (elected, event.payload, envelope_only) {
            for path in &entry.paths {
                if let Some(value) = value_at(payload, path) {
                    pairs.insert(std::borrow::Cow::Borrowed(path.as_str()), value);
                }
            }
        }
    }
    let mut frame = serde_json::to_string(&Frame {
        envelope: FrameEnvelope {
            session: event.session.as_ref(),
            run: event.run.as_ref(),
            turn: event.turn.as_deref(),
            kind: event.kind,
            sequence: event.sequence,
        },
        pairs: &pairs,
    })
    .expect("the distillate renders");
    frame.push('\n');
    if let (Some(entry), Some(payload), false) = (carried_paths, event.payload, envelope_only) {
        carry(&mut frame, &entry.paths, payload, &pairs);
    }
    Some(frame)
}

/// **The carried pairs ride in a member of their own, under three bounds**
/// (section 11): each carried path that `pairs` does not already hold crosses
/// in `carried`, in the order `paths` names them, but one whose value passes
/// the pair's bound, or whose addition would take this frame's carried pairs
/// past [`CARRY_FRAME_BOUND`] or the whole frame past
/// [`CARRYING_FRAME_BOUND`], which is named in `elided` instead. A path the
/// payload does not hold is in neither: a miss costs nothing. This is
/// selection by a size measured, never a value computed.
///
/// **The names are paid for first**, every path that could be left out
/// counted before any pair crosses, so naming one never takes the frame past
/// its bound. A frame past [`CARRYING_ELECTED_BOUND`] gains nothing.
fn carry(
    frame: &mut String,
    paths: &[String],
    payload: &RawValue,
    pairs: &BTreeMap<std::borrow::Cow<'_, str>, &RawValue>,
) {
    if frame.len() > CARRYING_ELECTED_BOUND {
        return;
    }
    let mut read: Vec<(&str, &RawValue)> = Vec::new();
    for path in paths {
        let path = path.as_str();
        if pairs.contains_key(path) || read.iter().any(|(held, _)| *held == path) {
            continue;
        }
        if let Some(value) = value_at(payload, path) {
            read.push((path, value));
        }
    }
    let names: usize = read.iter().map(|(path, _)| spelled(path) + 1).sum();
    let room = CARRYING_FRAME_BOUND
        .saturating_sub(frame.len() + CARRYING_MEMBERS + names)
        .min(CARRY_FRAME_BOUND);

    let mut carried: BTreeMap<&str, &RawValue> = BTreeMap::new();
    let mut elided: Vec<&str> = Vec::new();
    let mut held = 0usize;
    for (path, value) in read {
        // What the pair adds: its key as the frame spells it, the colon, the
        // value's raw spelling and one separating comma.
        let size = spelled(path) + 1 + value.get().len() + 1;
        if value.get().len() > CARRY_PAIR_BOUND || held + size > room {
            elided.push(path);
            continue;
        }
        held += size;
        carried.insert(path, value);
    }

    // The two members stand after `pairs`, inside the frame's closing brace.
    frame.truncate(frame.len() - "}\n".len());
    if !carried.is_empty() {
        frame.push_str(",\"carried\":");
        frame.push_str(&serde_json::to_string(&carried).expect("the carried pairs render"));
    }
    if !elided.is_empty() {
        frame.push_str(",\"elided\":");
        frame.push_str(&serde_json::to_string(&elided).expect("the names render"));
    }
    frame.push_str("}\n");
}

/// How many bytes a path takes as a JSON string, its quotes included.
fn spelled(path: &str) -> usize {
    serde_json::to_string(path).map_or(path.len() + 2, |text| text.len())
}

/// Walk a dotted key path through raw JSON, returning the raw text at the
/// leaf. Each step reparses one object's keys and nothing else, so the value
/// that crosses is byte-identical to the canonical form's spelling. A path
/// the payload does not hold is simply absent from the pairs: a miss costs
/// nothing, per the charter.
fn value_at<'a>(payload: &'a RawValue, path: &str) -> Option<&'a RawValue> {
    let mut cursor = payload;
    for segment in path.split('.') {
        let object: BTreeMap<std::borrow::Cow<'_, str>, &RawValue> =
            serde_json::from_str(cursor.get()).ok()?;
        cursor = object.get(segment)?;
    }
    Some(cursor)
}

/// The applied tee: the election and the seam's end, held by the recorder
/// once the harness attaches it at load. Opening writes the election as the
/// channel's first traffic, per the contract.
pub struct Tee {
    election: Election,
    channel: UnixStream,
    cut: CutMark,
}

/// **Whether an ask beside the tee was cut** (#730). The coordinator loop's asks
/// and the tee's lines go out on one channel. An ask that the channel took only
/// in part stands there as half a line, and the member would read the tee's next
/// line joined to it. So whoever sends the asks sets this, and the tee writes
/// nothing more.
#[derive(Debug, Clone, Default)]
pub struct CutMark(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl CutMark {
    /// An ask went out in part.
    pub fn set(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }

    fn is_set(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }
}

impl Tee {
    /// Stand the tee on a channel: the opener goes first, and the stream is
    /// then set nonblocking because the contract forbids backpressure onto
    /// the turn path in any form.
    ///
    /// **The opener is sent blocking, under a send timeout of ten seconds**
    /// (`weaver-trace-Spec` section 11), one `send` of the whole frame, since
    /// the laid schema grows it past any socket buffer a nonblocking write
    /// could rely on. The timeout bounds each wait for room, and room frees
    /// only as the member reads whole a buffer the send queued, so a member
    /// that reads in small pieces can meet it too. **A send that fails, times out or returns short shuts
    /// the channel down for both directions** before `open` fails, so every
    /// clone of the descriptor, the harness's state seam included, meets the
    /// end, and the member never waits on half an opener.
    pub fn open(
        channel: UnixStream,
        session: String,
        election: Election,
        schema: Option<LaidSchema>,
    ) -> std::io::Result<Tee> {
        Tee::open_over(channel, session, election, schema, None)
    }

    /// [`Tee::open`] for a load, whose opener says what is to happen with the
    /// member's changes file.
    pub fn open_over(
        channel: UnixStream,
        session: String,
        election: Election,
        schema: Option<LaidSchema>,
        changes: Option<Changes>,
    ) -> std::io::Result<Tee> {
        let frame = opener_over(&session, &election, schema.as_ref(), changes);
        if let Err(error) = send_opener(&channel, frame.as_bytes()) {
            let _ = channel.shutdown(std::net::Shutdown::Both);
            return Err(error);
        }
        channel.set_nonblocking(true)?;
        Ok(Tee {
            election,
            channel,
            cut: CutMark::default(),
        })
    }

    /// The tee, with the mark of whoever asks on the same channel.
    #[must_use]
    pub fn beside(self, cut: CutMark) -> Tee {
        Tee { cut, ..self }
    }

    /// Whether an ask beside it was cut, and so nothing more crosses.
    pub(crate) fn cut(&self) -> bool {
        self.cut.is_set()
    }

    /// Feed one canonical line. `false` means the seam is broken and the
    /// tee is done: the cheapest honest answer is to stop distilling until
    /// the next load, per the contract's dead-peer clause. The distillate
    /// is lost, never the turn. So is every one after an ask that was cut
    /// ([`CutMark`]).
    pub fn feed(&mut self, line: &str) -> bool {
        if self.cut() {
            return false;
        }
        match distill(line, &self.election) {
            Some(frame) => self.send(frame.as_bytes()),
            None => true,
        }
    }

    /// Write one frame whole or give the seam up. A peer whose buffer is
    /// full has stalled for longer than any healthy custodian ever is, and
    /// waiting on it would be backpressure, so `WouldBlock` is treated as
    /// the same breakage a closed peer is.
    ///
    /// After `false` the caller detaches the tee. **The drop does not close
    /// the channel where the harness's state seam holds a clone of the same
    /// socket**, as every serving run's does, so a truncated tail can stand
    /// ahead of the seam's next ask, and every distillate after the detach is
    /// lost while the seam still answers. The recorder therefore marks the
    /// tee lost, and the harness takes no save point after it (the
    /// operator's ruling of 2026-10-08 on #99, R1): the holdings stopped
    /// growing at the detach, and a save point of them would be stale.
    fn send(&mut self, mut bytes: &[u8]) -> bool {
        while !bytes.is_empty() {
            match self.channel.write(bytes) {
                Ok(0) => return false,
                Ok(written) => bytes = &bytes[written..],
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
        true
    }
}

/// **The opener's one blocking send** (`weaver-trace-Spec` section 11): the
/// channel blocking under the send timeout, one `send` of the whole frame,
/// and any answer but every byte sent an error. A stream socket's blocking
/// send returns short only where the timeout or a signal cut it, and the
/// Spec reads a short send as a failed one. `SO_SNDTIMEO` bounds each wait
/// for room in the peer's buffer, so a peer that keeps reading is waited on
/// past it, within the load bound.
fn send_opener(channel: &UnixStream, frame: &[u8]) -> std::io::Result<()> {
    channel.set_nonblocking(false)?;
    channel.set_write_timeout(Some(opener_send_timeout()))?;
    let mut channel_ref = channel;
    let sent = channel_ref.write(frame)?;
    channel.set_write_timeout(None)?;
    if sent != frame.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::WriteZero,
            format!("the opener was sent short: {sent} of {} bytes", frame.len()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
