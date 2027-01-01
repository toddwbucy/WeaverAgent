//! conforms: harness-timestamps-stamped-at-authoring
//! conforms: harness-licensed-combinations-refused-before-submit
//! conforms: harness-refused-submission-not-retried
//! conforms: harness-nothing-waits-on-the-sink
//! conforms: harness-faults-authored-as-events
//! conforms: harness-fault-payload-carried-unchanged
//!
//! Trace authorship, per `weaver-coordinator-Spec` section 4: the authoring half
//! of `weaver-coordinator-trace-contract`, one module with one submit path. The
//! harness is the sole author and the recorder never infers anything it was
//! not handed.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use weaver_trace::{
    Envelope, Event, Kind, MonotonicNs, Payload, RunRef, Sequence, SessionRef, Subsystem, TurnRef,
    raw_payload,
};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{RunId, SessionId, TurnKey};

use crate::failure::UnlicensedMessage;
use crate::record::{Record, RecordFailure};

/// The authoring path: holds the run's identity and the origin of its
/// monotonic clock, and stamps both timestamps at authoring from the standard
/// library's two clocks. The recorder's clock is never consulted, the contract
/// denying it the fields.
///
/// The monotonic reading is nanoseconds since the run's origin, an origin only
/// the author holds, so a component stamping its own report would carry a
/// reading placeable in no run.
pub struct Author {
    session: SessionRef,
    run: RunRef,
    origin: Instant,
}

impl Author {
    /// The origin is captured when the `load` event is authored, which is the
    /// first act of the run, so this constructor runs at that moment.
    pub fn new(session: &SessionId, run: &RunId) -> Self {
        Author {
            session: convert_session(session),
            run: convert_run(run),
            origin: Instant::now(),
        }
    }

    /// The run every event of this author stands in.
    pub(crate) fn run(&self) -> &str {
        &self.run.0
    }

    /// Authors one event and submits it. Both timestamps are stamped here.
    ///
    /// A refusal is not treated as recorded, not projected, and not retried
    /// under a new sequence: a refusal on the authoring path is a defect in
    /// the author, and it surfaces as a fault rather than a retry. Nothing on
    /// any turn path waits on the sink - the working structure's return is the
    /// acknowledgment the interior proceeds on.
    pub fn author(
        &self,
        recorder: &mut Record,
        kind: Kind,
        subsystem: Subsystem,
        turn: Option<&TurnKey>,
        payload: Option<Payload>,
    ) -> Result<Sequence, RecordFailure> {
        recorder.submit(self.event(kind, subsystem, turn, payload))
    }

    /// Stamp once before the caller lends the admitted event to a managed
    /// writer. Management progress cannot change these authored facts.
    pub(crate) fn event(
        &self,
        kind: Kind,
        subsystem: Subsystem,
        turn: Option<&TurnKey>,
        payload: Option<Payload>,
    ) -> Event {
        Event {
            envelope: Envelope {
                session: self.session.clone(),
                run: self.run.clone(),
                turn: turn.map(convert_turn),
                // The recorder assigns the run-scoped sequence; a caller
                // cannot author a gapless order.
                sequence: Sequence(0),
                kind,
                subsystem,
                causal_parent: None,
                wall_ms: wall_clock_millis(),
                monotonic_ns: MonotonicNs(self.origin.elapsed().as_nanos() as u64),
            },
            payload,
        }
    }

    /// Authors one diagnostic-native event and submits it, per
    /// `weaver-diagnostic-Spec` section 3: the replay's own kinds exist in
    /// no serving vocabulary and convert from nothing, so they are composed
    /// here in the diagnostic vocabulary directly, stamped by the same
    /// clocks at the same moment the serving road stamps.
    pub fn author_diagnostic(
        &self,
        recorder: &mut Record,
        kind: weaver_diagnostic::Kind,
        turn: Option<&TurnKey>,
        payload: Option<weaver_diagnostic::Payload>,
    ) -> Result<weaver_diagnostic::Sequence, RecordFailure> {
        recorder.submit_diagnostic(self.diagnostic_event(kind, turn, payload))
    }

    pub(crate) fn diagnostic_event(
        &self,
        kind: weaver_diagnostic::Kind,
        turn: Option<&TurnKey>,
        payload: Option<weaver_diagnostic::Payload>,
    ) -> weaver_diagnostic::Event {
        weaver_diagnostic::Event {
            envelope: weaver_diagnostic::Envelope {
                session: weaver_diagnostic::SessionRef(self.session.0.clone()),
                run: weaver_diagnostic::RunRef(self.run.0.clone()),
                turn: turn.map(|t| weaver_diagnostic::TurnRef(t.0.clone())),
                // The recorder assigns the run-scoped sequence, as the
                // serving road's does.
                sequence: weaver_diagnostic::Sequence(0),
                kind,
                subsystem: weaver_diagnostic::Subsystem::Coordinator,
                causal_parent: None,
                wall_ms: wall_clock_millis(),
                monotonic_ns: weaver_diagnostic::MonotonicNs(
                    self.origin.elapsed().as_nanos() as u64
                ),
            },
            payload,
        }
    }

    /// The session's reference, for the one reader that names it in a
    /// payload: `replay.identity` carries the replayed session, which the
    /// contract makes the declared session's own name.
    pub fn session(&self) -> &str {
        &self.session.0
    }

    /// Authors a message event after judging it against the licensing rule.
    /// An unlicensed message is refused by this crate and never submitted,
    /// because the recorder judges the envelope and never the interior.
    pub fn author_message(
        &self,
        recorder: &mut Record,
        message: &Message,
        turn: &TurnKey,
    ) -> Result<Result<Sequence, RecordFailure>, UnlicensedMessage> {
        licensed(message)?;
        let kind = match message.role {
            Role::System => Kind::MessageSystem,
            Role::User => Kind::MessageUser,
            Role::Assistant => Kind::MessageAssistant,
            // **The tool-result door is the grant's and never this one**, per
            // `weaver-coordinator-Spec` section 6: a message this door authored
            // from a supplied block would be a fabricated result entering the
            // record, so the role refuses here and `author_tool_result` is
            // the one door, taking the granted value the gate exchange
            // constructed.
            Role::ToolResult => {
                return Err(UnlicensedMessage {
                    role: "tool_result",
                    block: "granted-door-only",
                });
            }
            // The role set grows with the conversation model, and a role this
            // crate cannot map to an event kind is not authorable.
            _ => {
                return Err(UnlicensedMessage {
                    role: "unmapped",
                    block: "any",
                });
            }
        };
        let rendered = serde_json::to_string(message).map_err(|_| UnlicensedMessage {
            role: "any",
            block: "unrenderable",
        })?;
        let payload = raw_payload(&rendered).ok_or(UnlicensedMessage {
            role: "any",
            block: "unrenderable",
        })?;
        Ok(self.author(
            recorder,
            kind,
            Subsystem::Coordinator,
            Some(turn),
            Some(Payload::Message(payload)),
        ))
    }

    /// Authors one seated identity message as `message.system`, the door for
    /// the prefix and the only turnless message door, per
    /// `weaver-coordinator-Spec` section 6.1. The prefix is seated at open through
    /// the declaration and passes `author_message` at no point, so before
    /// this door the accumulation rule of `weaver-trace-PRD` section 3.2
    /// based the effective context on a fact the record did not hold.
    ///
    /// **The turn is absent rather than borrowed from the turn that follows**,
    /// a prefix preceding every turn of the run, on the precedent the
    /// classify pair set for an exchange belonging to no turn.
    ///
    /// **Every role but system refuses here**, on the reasoning
    /// `author_message` refuses a tool result: a door that writes what it was
    /// not built for launders a bad declaration into a record that looks well
    /// formed. **A message carrying nothing, and a text block carrying no
    /// text, refuse here too**, the identity door's four rules of
    /// `weaver-types-Spec` section 5 judged at the one door that writes the
    /// prefix, in a `Seeding` run: an empty prefix is the empty turn by another
    /// route, and the door writes no turn for it. A load writes none.
    ///
    /// conforms: harness-identity-door-writes-system-only
    pub fn author_identity(
        &self,
        recorder: &mut Record,
        message: &Message,
    ) -> Result<Result<Sequence, RecordFailure>, UnlicensedMessage> {
        if !matches!(message.role, Role::System) {
            return Err(UnlicensedMessage {
                role: role_name(&message.role),
                block: "identity-door-system-only",
            });
        }
        licensed(message)?;
        if message.content.is_empty() {
            return Err(UnlicensedMessage {
                role: "system",
                block: "identity-door-empty-message",
            });
        }
        if message
            .content
            .iter()
            .any(|block| matches!(block, ContentBlock::Text { text } if text.is_empty()))
        {
            return Err(UnlicensedMessage {
                role: "system",
                block: "identity-door-empty-text",
            });
        }
        let rendered = serde_json::to_string(message).map_err(|_| UnlicensedMessage {
            role: "system",
            block: "unrenderable",
        })?;
        let payload = raw_payload(&rendered).ok_or(UnlicensedMessage {
            role: "system",
            block: "unrenderable",
        })?;
        Ok(self.author(
            recorder,
            Kind::MessageSystem,
            Subsystem::Coordinator,
            None,
            Some(Payload::Message(payload)),
        ))
    }

    /// Authors the `recall` event for an answered state-seam ask that feeds
    /// a turn, per `weaver-trace-Spec` section 3's recall clause: the ask as
    /// it was sent and the identities of the events custody answered with,
    /// never their pairs, turnless. **Called before the answer reaches its
    /// consumer**, on the announce-after-record rule the flush follows: a
    /// loop that built its input from an answer the record did not yet hold
    /// could act on it and leave no trace of what it was given. An ask that
    /// was not answered is never this door's, a dead seam being the refusal's
    /// or the fault's to record. The enter's identity ask, which feeds the
    /// open, is [`Self::author_identity_recall`]'s, and [`TurnAsk`] has no
    /// variant for it.
    ///
    /// `omitted` is what the member left out for the answer's size, on a
    /// recall of the `recall` verb alone.
    ///
    /// `turn` is the pass's where a loop asked inside one, per
    /// `weaver-trace-Spec` section 3, and `None` for the replay port.
    pub fn author_recall(
        &self,
        recorder: &mut Record,
        ask: TurnAsk,
        last_turns: Option<u64>,
        answered: &[crate::state::Recalled],
        omitted: Option<weaver_trace::RecallOmitted>,
        turn: Option<&TurnKey>,
    ) -> Result<Sequence, RecordFailure> {
        let mut account = recall_account(ask.verb(), last_turns, answered);
        account.omitted = omitted;
        self.author_account(recorder, account, turn)
    }

    /// **Authors the `loop.ask` of one answered ask**, per `weaver-trace-Spec`
    /// section 3 and `weaver-coordinator-loop-contract` section 2.2: the ask, its
    /// tag, its arguments and the value returned, each spliced as the caller
    /// rendered it, in whichever of their two forms keeps the line within
    /// [`weaver_trace::LOOP_ASK_LINE_BOUND`]. **The value gives way first**:
    /// both whole where the line fits, else the value as its digest and
    /// length, else both so. The measure is the recorder's own render of the
    /// event it would submit next, taken before the submission, because a
    /// refused submission latches the record and is never tried twice.
    ///
    /// **The arguments and the value arrive as the raw JSON the relay
    /// rendered** and are spliced as they stand, never parsed into
    /// `serde_json`'s value, which sorts an object's members: a written value
    /// keeps the order the loop sent its members in, as the loop contract's
    /// section 2.2 spells it, and the record holds that spelling. **The
    /// caller owes the compact spelling**, which the digest forms are taken
    /// over: the relay renders its own values with `serde_json`, and a
    /// written value reaches here only after the relay has checked it against
    /// the contract's fixed spelling. **`written` is a found read's alone**
    /// (`weaver-trace-Spec` section 3) and stands whole in every form, as
    /// does `origin`, a query's mark where the member answered one; the
    /// payload's members arrive in the order the event spells them, so a
    /// bundle would only rename the list.
    #[allow(clippy::too_many_arguments)]
    pub fn author_loop_ask(
        &self,
        recorder: &mut Record,
        turn: &TurnKey,
        ask: &str,
        tag: u64,
        arguments: &serde_json::value::RawValue,
        value: &serde_json::value::RawValue,
        written: Option<&weaver_trace::Written>,
        origin: Option<weaver_trace::Origin>,
    ) -> Result<Sequence, RecordFailure> {
        let arguments = arguments.get();
        let value = value.get();
        let whole = |text: &str| {
            Some(serde_json::value::RawValue::from_string(text.to_owned()).expect("rendered JSON"))
        };
        let digest = |text: &str| {
            use sha2::{Digest, Sha256};
            (
                format!("{:x}", Sha256::digest(text.as_bytes())),
                text.len() as u64,
            )
        };
        let (value_sha256, value_bytes) = digest(value);
        let (arguments_sha256, arguments_bytes) = digest(arguments);
        let forms = [
            weaver_trace::LoopAsk {
                ask: ask.to_owned(),
                tag,
                arguments: whole(arguments),
                arguments_sha256: None,
                arguments_bytes: None,
                value: whole(value),
                value_sha256: None,
                value_bytes: None,
                written: written.cloned(),
                translate_ns: None,
                script_ns: None,
                origin,
            },
            weaver_trace::LoopAsk {
                ask: ask.to_owned(),
                tag,
                arguments: whole(arguments),
                arguments_sha256: None,
                arguments_bytes: None,
                value: None,
                value_sha256: Some(value_sha256.clone()),
                value_bytes: Some(value_bytes),
                written: written.cloned(),
                translate_ns: None,
                script_ns: None,
                origin,
            },
            weaver_trace::LoopAsk {
                ask: ask.to_owned(),
                tag,
                arguments: None,
                arguments_sha256: Some(arguments_sha256),
                arguments_bytes: Some(arguments_bytes),
                value: None,
                value_sha256: Some(value_sha256),
                value_bytes: Some(value_bytes),
                written: written.cloned(),
                translate_ns: None,
                script_ns: None,
                origin,
            },
        ];
        let mut chosen = None;
        for form in forms {
            let event = self.event(
                Kind::LoopAsk,
                Subsystem::Coordinator,
                Some(turn),
                Some(Payload::LoopAsk(form)),
            );
            let fits = recorder
                .serving_rendered_len(&event)
                .is_some_and(|len| len <= weaver_trace::LOOP_ASK_LINE_BOUND);
            chosen = Some(event);
            if fits {
                break;
            }
        }
        // The last form, digests alone, is submitted even unmeasured: its
        // line is far under the bound, a found read's `written` included,
        // whose `run` the read port admits only within a run id's bound of
        // 128 printable ASCII bytes (`weaver-coordinator-state-contract` section
        // 2), and a recorder that refuses it latches as at any refused
        // submission.
        recorder.submit(chosen.expect("three forms"))
    }

    /// Authors the `recall` of the enter's identity ask, the load's record of
    /// what it seated, per `weaver-coordinator-Spec` section 6.1 on the operator's
    /// ruling of 2026-11-18 (#617): the answer's identities as
    /// [`Self::author_recall`] names them, and beside them `seated`, the
    /// digest of each message the open seats, taken here from those messages
    /// ([`crate::state::seated_digests`]) so the record names the bytes seated
    /// and no caller's claim about them. `seated` is absent only where the
    /// answer did not parse into messages, an enter that then refuses and
    /// seats nothing.
    pub fn author_identity_recall(
        &self,
        recorder: &mut Record,
        answered: &[crate::state::Recalled],
        seated: Option<&[weaver_traits::Message]>,
    ) -> Result<Sequence, RecordFailure> {
        let mut account = recall_account(weaver_trace::RecallVerb::Identity, None, answered);
        account.seated = seated.map(crate::state::seated_digests);
        // The enter's identity recall is turnless.
        self.author_account(recorder, account, None)
    }

    /// **Authors the fault of an answer that did not fit**, where the seam's
    /// last ask met one: the ask, the answer's size and the bound. The member
    /// lives, so this is no `state_lost`.
    pub(crate) fn author_past_bound(
        &self,
        recorder: &mut Record,
        seam: Option<&mut crate::state::StateSeam>,
        turn: Option<&TurnKey>,
    ) {
        let Some(past) = seam.and_then(crate::state::StateSeam::take_past_bound) else {
            return;
        };
        let account = serde_json::json!({
            "organ": "state",
            "ask": past.ask,
            "bytes": past.bytes,
            "bound": past.bound,
        });
        // Latched on a failure (#116).
        let _ = self.author_fault(
            recorder,
            Subsystem::Coordinator,
            turn,
            &harness_report(
                weaver_types::FaultCase::StateAnswerPastBound,
                &account.to_string(),
            ),
        );
    }

    /// **Authors the fault of an ask that got no answer and left the seam
    /// standing**: an answer that did not fit, or none inside the bound. Each
    /// such ask has its own, so a member that hangs is never silent (#1120).
    pub(crate) fn author_missed_ask(
        &self,
        recorder: &mut Record,
        mut seam: Option<&mut crate::state::StateSeam>,
        turn: Option<&TurnKey>,
    ) {
        self.author_past_bound(recorder, seam.as_deref_mut(), turn);
        let Some(missed) = seam.and_then(crate::state::StateSeam::take_unanswered) else {
            return;
        };
        let account = serde_json::json!({
            "organ": "state",
            "ask": missed.ask,
            "waited_ms": missed.waited_ms,
        });
        // Latched on a failure (#116).
        let _ = self.author_fault(
            recorder,
            Subsystem::Coordinator,
            turn,
            &harness_report(
                weaver_types::FaultCase::StateUnanswered,
                &account.to_string(),
            ),
        );
    }

    fn author_account(
        &self,
        recorder: &mut Record,
        account: weaver_trace::RecallAccount,
        turn: Option<&TurnKey>,
    ) -> Result<Sequence, RecordFailure> {
        self.author(
            recorder,
            Kind::Recall,
            Subsystem::Coordinator,
            turn,
            Some(Payload::Recall(account)),
        )
    }

    /// Authors a tool-result message from the granted value, the one door
    /// for the role, per `weaver-coordinator-Spec` section 6: the record is
    /// minted from the grant at this site and nowhere else, so what enters
    /// the conversation as a tool result is what crossed the gate exchange.
    pub fn author_tool_result(
        &self,
        recorder: &mut Record,
        grant: &crate::tools::ToolResult,
        turn: &TurnKey,
    ) -> Result<Sequence, RecordFailure> {
        let message = Message {
            role: Role::ToolResult,
            content: vec![weaver_traits::ContentBlock::ToolResult(grant.block())],
        };
        let rendered = serde_json::to_string(&message).expect("a grant's record renders");
        let payload = raw_payload(&rendered).expect("a grant's record splices");
        self.author(
            recorder,
            Kind::MessageToolResult,
            Subsystem::Coordinator,
            Some(turn),
            Some(Payload::Message(payload)),
        )
    }

    /// Authors the `fault` event a reported condition becomes. The payload is
    /// the floor's fault report serialized whole, the `case` round-tripping
    /// by spelling and the `account` passing verbatim, per `weaver-types-Spec`
    /// section 4.2: a case exists before any `fault` event is authored, so no
    /// raw account reaches the record unclassified. The reporting organ named
    /// the case, this crate included, and this function classifies nothing.
    pub fn author_fault(
        &self,
        recorder: &mut Record,
        subsystem: Subsystem,
        turn: Option<&TurnKey>,
        report: &weaver_types::FaultReport,
    ) -> Result<Sequence, RecordFailure> {
        let malformed = || {
            RecordFailure::Serving(weaver_trace::Failure::RefusedOnSubmit {
                reason: weaver_trace::SubmitRefusal::PayloadMalformed,
            })
        };
        // **A report that will not render is latched** (#116): the record is
        // missing it as surely as one the recorder refused.
        let Some(payload) = serde_json::to_string(report)
            .ok()
            .and_then(|octets| raw_payload(&octets))
            .map(Payload::Fault)
        else {
            recorder.latch_unrendered();
            return Err(malformed());
        };
        self.author(recorder, Kind::Fault, subsystem, turn, Some(payload))
    }

    /// **A `model.unrecovered_call` event of the parse's report**, rendered
    /// here and latched on the record where it will not render (#116), the
    /// one road both the generation's and the re-feed's authoring take, per
    /// `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
    /// 2026-10-13 (#31). The report is the floor's shape the decode answer
    /// carried, spliced whole on the `refusal` precedent, and the subsystem
    /// is the decoder's, the parse that judged the fragment being its.
    pub fn author_unrecovered_call(
        &self,
        recorder: &mut Record,
        turn: &TurnKey,
        report: &weaver_types::UnrecoveredCall,
    ) -> Result<Sequence, RecordFailure> {
        let Some(payload) = serde_json::to_string(report)
            .ok()
            .and_then(|rendered| raw_payload(&rendered))
        else {
            recorder.latch_unrendered();
            return Err(RecordFailure::Serving(
                weaver_trace::Failure::RefusedOnSubmit {
                    reason: weaver_trace::SubmitRefusal::PayloadMalformed,
                },
            ));
        };
        self.author(
            recorder,
            Kind::ModelUnrecoveredCall,
            Subsystem::SpuDecoder,
            Some(turn),
            Some(Payload::UnrecoveredCall(payload)),
        )
    }

    /// **A `refusal` event of the record's refusal shape**, rendered here and
    /// latched on the record where it will not render (#116), the one road
    /// every refusal site takes.
    pub fn author_refusal(
        &self,
        recorder: &mut Record,
        turn: Option<&TurnKey>,
        record: &weaver_types::RefusalRecord,
    ) -> Result<Sequence, RecordFailure> {
        let Some(payload) = serde_json::to_string(record)
            .ok()
            .and_then(|rendered| raw_payload(&rendered))
        else {
            recorder.latch_unrendered();
            return Err(RecordFailure::Serving(
                weaver_trace::Failure::RefusedOnSubmit {
                    reason: weaver_trace::SubmitRefusal::PayloadMalformed,
                },
            ));
        };
        self.author(
            recorder,
            Kind::Refusal,
            Subsystem::Coordinator,
            turn,
            Some(Payload::Refusal(payload)),
        )
    }
}

/// **The record's spelling of a crossing of the gate** (`weaver-trace-Spec`
/// section 3, `exchange`): the channel's own exchange ID, and nothing minted.
/// None for an exchange of another channel, which never crossed the gate.
pub(crate) fn crossing(exchange: &weaver_types::ExchangeId) -> Option<weaver_trace::Exchange> {
    let opener = match exchange.opener {
        weaver_types::Opener::Gate => weaver_trace::Opener::Gate,
        weaver_types::Opener::Coordinator => weaver_trace::Opener::Coordinator,
        weaver_types::Opener::Admin | weaver_types::Opener::Spu => return None,
    };
    Some(weaver_trace::Exchange {
        opener,
        ordinal: exchange.ordinal,
    })
}

/// One of the tool bracket's two payloads with the exchange that carried the
/// call beside its members, absent where the call was never sent.
#[derive(serde::Serialize)]
struct Crossed<'a, T: serde::Serialize> {
    #[serde(flatten)]
    of: &'a T,
    #[serde(skip_serializing_if = "Option::is_none")]
    exchange: Option<weaver_trace::Exchange>,
}

/// Renders a tool bracket's payload, none where it will not render.
pub(crate) fn crossed_payload<T: serde::Serialize>(
    of: &T,
    exchange: Option<weaver_trace::Exchange>,
) -> Option<Payload> {
    let rendered = serde_json::to_string(&Crossed { of, exchange }).ok()?;
    raw_payload(&rendered).map(Payload::Deferred)
}

/// A report of this crate's own, the harness being an organ too, per apex
/// section 5.4, and therefore the renderer of its own accounts. The account
/// arrives as the JSON this crate wrote, and a string that does not parse is
/// this crate's own defect, answered by substituting the account with an
/// object that says so: the case survives and the fault still lands
/// classified, because every caller drops the authoring result, so refusing
/// here would lose the whole fault to a discarded error while the
/// substitution loses only the account and names the loss in the record.
pub fn harness_report(case: weaver_types::FaultCase, account: &str) -> weaver_types::FaultReport {
    let account =
        serde_json::value::RawValue::from_string(account.to_string()).unwrap_or_else(|_| {
            serde_json::value::RawValue::from_string(r#"{"account":"unrenderable"}"#.into())
                .expect("a literal object parses")
        });
    weaver_types::FaultReport { case, account }
}

/// The licensing rule of `weaver-traits-Spec` section 3, which this function
/// carries out and does not restate: an unlicensed pairing is refused here,
/// before submit, because the recorder judges the envelope and never the
/// interior.
pub fn licensed(message: &Message) -> Result<(), UnlicensedMessage> {
    for block in &message.content {
        let ok = matches!(
            (&message.role, block),
            (Role::System, ContentBlock::Text { .. })
                | (Role::User, ContentBlock::Text { .. })
                | (Role::Assistant, ContentBlock::Text { .. })
                | (Role::Assistant, ContentBlock::ToolCall(_))
                | (Role::Assistant, ContentBlock::UnrecoveredCall { .. })
                | (Role::ToolResult, ContentBlock::ToolResult(_))
        );
        if !ok {
            return Err(UnlicensedMessage {
                role: role_name(&message.role),
                block: block_name(block),
            });
        }
    }
    Ok(())
}

fn role_name(role: &Role) -> &'static str {
    match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::ToolResult => "tool_result",
        _ => "unknown",
    }
}

fn block_name(block: &ContentBlock) -> &'static str {
    match block {
        ContentBlock::Text { .. } => "text",
        ContentBlock::ToolCall(_) => "tool_call",
        ContentBlock::ToolResult(_) => "tool_result",
        ContentBlock::UnrecoveredCall { .. } => "unrecovered_call",
        _ => "unknown",
    }
}

/// The conversion the no-dependency rule of `weaver-trace-Spec` section 1
/// forces, a total function at the one site that submits.
fn convert_session(session: &SessionId) -> SessionRef {
    SessionRef(session.0.clone())
}

fn convert_run(run: &RunId) -> RunRef {
    RunRef(run.0.clone())
}

fn convert_turn(turn: &TurnKey) -> TurnRef {
    TurnRef(turn.0.clone())
}

pub(crate) fn wall_clock_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The state seam's asks whose answers feed a turn and never the open, the
/// verbs [`Author::author_recall`] records. The identity ask is not one: its
/// recall names what the open seats (#617) and has its own door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnAsk {
    /// The seat's recall after a flush.
    Recall,
    /// The replay port's whole-session ask.
    Replay,
}

impl TurnAsk {
    fn verb(self) -> weaver_trace::RecallVerb {
        match self {
            TurnAsk::Recall => weaver_trace::RecallVerb::Recall,
            TurnAsk::Replay => weaver_trace::RecallVerb::Replay,
        }
    }
}

/// The account of an answered ask, per `weaver-trace-Spec` section 3's recall
/// clause: the ask as it was sent and the identities of the events custody
/// answered with, a whole-session answer by its bounds and count. `seated` is
/// the identity door's to add.
pub(crate) fn recall_account(
    verb: weaver_trace::RecallVerb,
    last_turns: Option<u64>,
    answered: &[crate::state::Recalled],
) -> weaver_trace::RecallAccount {
    let identity = |event: &crate::state::Recalled| weaver_trace::RecalledIdentity {
        run: event.run.clone(),
        turn: event.turn.clone(),
        sequence: event.sequence.clone(),
        kind: event.kind.clone(),
    };
    // A whole-session answer is named by its bounds and its count, a
    // partial one by every identity it returned.
    let (returned, count) = match verb {
        weaver_trace::RecallVerb::Replay => {
            let bounds = match answered {
                [] => Vec::new(),
                [only] => vec![identity(only)],
                [first, .., last] => vec![identity(first), identity(last)],
            };
            (bounds, Some(answered.len() as u64))
        }
        weaver_trace::RecallVerb::Identity | weaver_trace::RecallVerb::Recall => {
            (answered.iter().map(identity).collect(), None)
        }
    };
    weaver_trace::RecallAccount {
        ask: weaver_trace::RecallAsk { verb, last_turns },
        returned,
        count,
        seated: None,
        omitted: None,
    }
}
