//! conforms: trace-sequence-gapless
//! conforms: trace-admission-precedes-fan-out
//! conforms: trace-queue-depth-not-config
//! conforms: trace-boundary-derived-not-stored
//! conforms: trace-whole-events-only
//! conforms: trace-pressure-reported-not-authored
//! conforms: trace-no-path-taking-constructor
//! conforms: trace-receive-site-takes-no-flag
//! conforms: trace-holds-no-recording-level
//! conforms: trace-receive-shape-pinned-by-doctest
//! conforms: trace-tee-no-turn-backpressure
//!
//! The emit path, the writer, and the commit boundary, per `weaver-trace-Spec`
//! sections 5 through 8. The recorder is the crate's principal type and owns
//! both sinks; the writer is a bounded queue and one thread draining to the
//! descriptor the harness was handed. Open takes descriptors and offers no
//! path-taking constructor, and this crate holds no recording level, because
//! none exists: everything produced is recorded.

use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::canonical::{Sequence, render};
use crate::event::{Event, Kind, Line, Payload, RunRef, SessionRef, TurnPath};
use crate::failure::{Failure, FieldName, SubmitRefusal, WriteError};
use crate::structure::{Record, WorkingStructure};
use crate::tee::Tee;

/// The queue's depth. A construction parameter of the deployment rather than a
/// configuration field, per `weaver-trace-Spec` section 6 - the composition
/// root supplies it when that root exists, and the receive shape's pin holds
/// the constructor to its four declared arguments until then. Generous
/// against loop 0's traffic.
pub const QUEUE_DEPTH: usize = 1024;

/// **The queue's slots reserved for the run's `unload`**
/// (`weaver-trace-Spec` section 7): every other record waits once the queue
/// holds `QUEUE_DEPTH - UNLOAD_RESERVE`, so the terminal event always has
/// room, however the sink stalls.
pub const UNLOAD_RESERVE: usize = 1;

/// **A run's `load` and its at most 256 `admin.act` records are admitted
/// without a submit's wait** (`weaver-trace-Spec` section 6): the harness
/// authors them while the queue holds nothing else, so the depth less the
/// reserve must exceed 257 however the sink stalls.
const _: () = assert!(QUEUE_DEPTH - UNLOAD_RESERVE > 257);

/// The depth at which pressure is reported rather than the depth of the queue
/// itself. An open election per section 12, settled by a measurement against a
/// real sink at a real rate; the interim value keeps the report ahead of the
/// queue filling.
pub const HIGH_WATER_MARK: usize = 768;

/// The interrogable state of the stream side, derived rather than stored:
/// committed is the highest sequence handed to the sink, admitted is the
/// highest assigned, queued is the difference, and a failed write is the last
/// error. Nothing about it survives the process.
#[derive(Debug, Clone, PartialEq)]
pub struct Boundary {
    pub committed: Option<Sequence>,
    pub admitted: Option<Sequence>,
    pub queued: usize,
    pub last_error: Option<WriteError>,
}

struct WriterShared {
    state: Mutex<WriterState>,
    drained: Condvar,
    /// **The writer abandoned** (#117): set by [`Recorder::abandon`], after
    /// the caller's last bounded drain expired.
    /// The records still queued are forfeited (`weaver-trace-PRD` section
    /// 4.2): the thread writes none it has not begun, and the writer's drop
    /// detaches it rather than wait on a sink that stopped taking writes.
    abandoned: std::sync::atomic::AtomicBool,
}

struct WriterState {
    committed: Option<Sequence>,
    last_error: Option<WriteError>,
    failed: Option<(Sequence, WriteError)>,
    /// **The drain's predicate, and it lives under the drain's mutex.**
    ///
    /// It was an `AtomicUsize` beside the mutex rather than inside it, which
    /// is a lost wakeup by construction: a waiter that has read the count and
    /// not yet reached `wait` holds the mutex, the writer needs no mutex to
    /// decrement and notify, so both can land in that window and the
    /// notification arrives before anyone is waiting for it. The waiter then
    /// sleeps on a count that is already zero and nothing will wake it.
    ///
    /// A condvar's predicate must be guarded by the condvar's mutex, which is
    /// what makes the wait atomic with respect to the change it waits for.
    /// Under the mutex the writer cannot decrement until the waiter has
    /// released it by sleeping, so the notify always finds the sleeper.
    queued: usize,
    /// **The run's peak depth** (#120; `weaver-trace-Spec` section 6): the
    /// highest `queued` has reached, raised at every enqueue and never
    /// lowered, reported at the leave as the evidence for [`QUEUE_DEPTH`].
    peak: usize,
}

/// The stream writer: one thread, one descriptor, whole events only. The
/// descriptor is a connected socket into the weaver-admin service's intake
/// (`weaver-trace-Spec` section 6), and the writer hands it one whole line,
/// its terminator included, per write. A short write is retried to
/// completion rather than reported as success, which `write_all` carries. The
/// writer only writes: the service's flow lines on the same socket are the
/// harness's to read. A service that stops or dies fails the next write with
/// `EPIPE`, the process ignoring `SIGPIPE` as Rust's runtime leaves it.
type QueueItem = (Sequence, Line);

struct Writer {
    queue: SyncSender<QueueItem>,
    shared: Arc<WriterShared>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    fn start(sink: OwnedFd) -> Writer {
        let (queue, receiver): (SyncSender<QueueItem>, Receiver<QueueItem>) =
            sync_channel(QUEUE_DEPTH);
        let shared = Arc::new(WriterShared {
            state: Mutex::new(WriterState {
                committed: None,
                last_error: None,
                failed: None,
                queued: 0,
                peak: 0,
            }),
            drained: Condvar::new(),
            abandoned: std::sync::atomic::AtomicBool::new(false),
        });
        let thread_shared = Arc::clone(&shared);
        let mut file = File::from(sink);
        let thread = std::thread::spawn(move || {
            while let Ok((sequence, line)) = receiver.recv() {
                // A write failure is terminal: committed never advances past
                // the first failed sequence, and every later queued record is
                // discarded with its accounting kept consistent, so a drain
                // returns rather than hanging on a dead sink.
                let already_failed = thread_shared
                    .state
                    .lock()
                    .expect("writer state")
                    .failed
                    .is_some();
                // An abandoned writer begins no further record: the run's
                // tail is forfeited, never written after the run is done.
                let abandoned = thread_shared
                    .abandoned
                    .load(std::sync::atomic::Ordering::Acquire);
                let outcome =
                    (!already_failed && !abandoned).then(|| file.write_all(line.as_bytes()));
                // **The decrement and the notify happen under the mutex the
                // drain waits on.** That is what closes the window: a waiter
                // between its predicate read and its `wait` still holds this
                // lock, so this thread cannot reach the decrement until the
                // waiter has released it by sleeping.
                let mut state = thread_shared.state.lock().expect("writer state");
                match outcome {
                    Some(Ok(())) => state.committed = Some(sequence),
                    Some(Err(e)) => {
                        let err = WriteError::from(&e);
                        state.last_error = Some(err.clone());
                        state.failed = Some((sequence, err));
                    }
                    None => {}
                }
                state.queued -= 1;
                drop(state);
                thread_shared.drained.notify_all();
            }
        });
        Writer {
            queue,
            shared,
            thread: Some(thread),
        }
    }

    fn enqueue(&self, sequence: Sequence, line: Line, unload: bool) {
        // **The reserve** ([`UNLOAD_RESERVE`]): any record but the run's
        // `unload` waits here until the queue holds fewer than the depth
        // less the reserve, the writer notifying on every record it takes,
        // so the terminal event's slot is never another record's.
        let mut state = self.shared.state.lock().expect("writer state");
        while !unload && state.queued >= QUEUE_DEPTH - UNLOAD_RESERVE {
            state = self.shared.drained.wait(state).expect("writer state");
        }
        state.queued += 1;
        let depth = state.queued;
        drop(state);
        // A full queue blocks here until the writer frees space: the
        // deployment's loss bound expressed as backpressure rather than loss,
        // reached only after the high-water report warned the harness. After a
        // terminal write failure the writer discards, so the block cannot
        // outlive a dead sink. A send failure means the writer thread is
        // gone, surfaced through the boundary's last error.
        if self.queue.send((sequence, line)).is_ok() {
            // **The peak counts only a record the queue took** (#120): a send
            // that fails took no slot, so its brief count is not a depth.
            let mut state = self.shared.state.lock().expect("writer state");
            state.peak = state.peak.max(depth);
        } else {
            let mut state = self.shared.state.lock().expect("writer state");
            state.queued -= 1;
            state.last_error = Some(WriteError {
                os_error: None,
                message: "writer thread terminated".to_string(),
            });
            drop(state);
            // **This path must notify and the reason is that nothing else
            // can.** The send failed because the writer thread is gone, so
            // the receive loop that carries the other notify has already
            // ended. A drain waiting here would sleep on a count this line
            // just took to zero with no thread left to wake it, which is not
            // a narrow window but every time the two overlap.
            self.shared.drained.notify_all();
        }
    }

    /// The depth now against the mark, and the run's peak, read under one
    /// lock.
    fn pressure(&self) -> Pressure {
        let state = self.shared.state.lock().expect("writer state");
        Pressure {
            queued: state.queued,
            over_mark: state.queued > HIGH_WATER_MARK,
            peak: state.peak,
        }
    }

    /// The failure a later submission surfaces: the first failed write, named
    /// with its record, or a dead writer thread.
    fn standing_failure(&self) -> Option<Failure> {
        let state = self.shared.state.lock().expect("writer state");
        if let Some((sequence, source)) = &state.failed {
            return Some(Failure::CommitFailed {
                sequence: *sequence,
                source: source.clone(),
            });
        }
        state
            .last_error
            .as_ref()
            .map(|err| Failure::WriteTargetUnusable {
                source: err.clone(),
            })
    }

    fn wait_drained(&self) -> Result<(), Failure> {
        let mut state = self.shared.state.lock().expect("writer state");
        while state.queued > 0 {
            state = self.shared.drained.wait(state).expect("writer state");
        }
        match &state.failed {
            Some((sequence, source)) => Err(Failure::CommitFailed {
                sequence: *sequence,
                source: source.clone(),
            }),
            None => match &state.last_error {
                Some(err) => Err(Failure::WriteTargetUnusable {
                    source: err.clone(),
                }),
                None => Ok(()),
            },
        }
    }

    /// [`Writer::wait_drained`] with a deadline: what is still queued at it
    /// is named and forfeited to the wait, the writer going on with it.
    fn wait_drained_by(&self, deadline: std::time::Instant) -> Result<Drained, Failure> {
        let mut state = self.shared.state.lock().expect("writer state");
        while state.queued > 0 {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Ok(Drained::Expired {
                    queued: state.queued,
                });
            }
            state = self
                .shared
                .drained
                .wait_timeout(state, remaining)
                .expect("writer state")
                .0;
        }
        drop(state);
        self.wait_drained().map(|()| Drained::Emptied)
    }

    fn boundary(&self, admitted: Option<Sequence>) -> Boundary {
        let state = self.shared.state.lock().expect("writer state");
        Boundary {
            committed: state.committed,
            admitted,
            queued: state.queued,
            last_error: state.last_error.clone(),
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // Closing the channel ends the thread's loop; the join keeps the
        // descriptor's writes ordered before the process moves on.
        let (closed, _) = sync_channel::<QueueItem>(1);
        let _ = std::mem::replace(&mut self.queue, closed);
        // **An abandoned writer is detached, not joined** (#117): its thread
        // may be blocked in a write the sink will never take, and the worker
        // must still exit. It writes no record it has not begun; one already
        // in its write lands whole if the sink unblocks before the process
        // ends, a line the run admitted in its sequence, and the process's
        // exit ends the thread.
        if self
            .shared
            .abandoned
            .load(std::sync::atomic::Ordering::Acquire)
        {
            drop(self.thread.take());
        } else if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The recorder: the crate's principal type, owning the working structure and
/// the writer, per `weaver-trace-Spec` section 5. The emit path fans out to
/// both in one act, so one item holds both, and nothing else in the crate can
/// append to the structure or enqueue to the writer.
pub struct Recorder {
    session: SessionRef,
    run: RunRef,
    next: u64,
    structure: WorkingStructure,
    writer: Writer,
    tee: Option<Tee>,
    /// **Whether an attached tee has detached**, set once and never cleared
    /// (the operator's ruling of 2026-10-08 on #99, R1): a detached tee drops
    /// every distillate after it while the state seam, a clone of the same
    /// socket, still answers, so the harness asks this before it takes a
    /// save point and refuses one over holdings that stopped growing. **It
    /// holds the first sequence the tee did not carry**, the line whose feed
    /// failed, which the harness records (`weaver-trace-Spec` section 3,
    /// `state.filtered`'s `tee_lost_at`).
    tee_lost: Option<Sequence>,
    /// Whether the tee is lent to a side run's recorder now
    /// (`weaver-coordinator-Spec` section 6.3).
    tee_lent: bool,
    /// **Whether this run's turn rule admits a turnless `state.write`**,
    /// fixed at the receive (`weaver-trace-Spec` section 3).
    turnless_writes: TurnlessWrites,
    /// **Whether the run's one `state.clear` stands**, set once admitted:
    /// a second is refused, and under [`TurnlessWrites::Tables`] a turnless
    /// `state.write` is refused before it (`weaver-trace-Spec` section 5).
    cleared: bool,
}

/// **Whether the run's turn rule admits a turnless `state.write`**
/// (`weaver-trace-Spec` sections 3 and 5, on the operator's ruling of
/// 2026-12-10): `Admitted` for a `Seeding` run alone, whose harness authors one
/// turnless write per seeded entry, and `Refused` under every other binding.
/// The rule reads this and nothing in the event, so no event can claim the
/// exception for itself. **`Tables`** is a tables-form `Seeding` run's, which
/// admits turnless writes after its one turnless `state.clear` and alone admits
/// that clear (`weaver-trace-Spec` section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnlessWrites {
    Refused,
    Admitted,
    Tables,
}

impl Recorder {
    /// The crate's one constructor and its one receive site. It accepts an
    /// `OwnedFd` and nothing that could name a path, and it takes no flag
    /// argument about the descriptor: close-on-exec is supplied by the harness
    /// at its own receive, and the sink is a connected socket, which has no
    /// seek to forbid, so no append-only flag is owed (`weaver-trace-Spec`
    /// section 7). `turnless_writes` is the run's, the harness's from the
    /// binding it entered.
    pub fn receive(
        sink: OwnedFd,
        run: RunRef,
        session: SessionRef,
        turnless_writes: TurnlessWrites,
    ) -> Result<Self, Failure> {
        Ok(Recorder {
            turnless_writes,
            session,
            run,
            next: 0,
            structure: WorkingStructure::new(),
            writer: Writer::start(sink),
            tee: None,
            tee_lost: None,
            tee_lent: false,
            cleared: false,
        })
    }

    /// Attach the tee, per `weaver-trace-PRD` section 11: the harness
    /// applies it as the one party that writes, at load, after standing the
    /// state seam. The recorder feeds every admitted line through it, and a
    /// broken seam detaches it silently - the distillate is lost, never the
    /// turn, per the contract's dead-peer clause.
    pub fn attach_tee(&mut self, tee: Tee) {
        self.tee = Some(tee);
    }

    /// **Lends the tee to a side run's recorder** (`weaver-coordinator-Spec`
    /// section 6.3): while it is lent, no line of this record reaches the
    /// member. It is the same tee on the same stream, so the member reads no
    /// second opener. `None` where none stands, and then nothing is lent.
    pub fn lend_tee(&mut self) -> Option<Tee> {
        let tee = self.tee.take();
        self.tee_lent = tee.is_some();
        tee
    }

    /// **Takes a lent tee back from the side run's recorder.** `None` says
    /// that it detached there, and so this record's next line is the first
    /// one that it does not carry. Where nothing was lent nothing changes.
    pub fn take_tee_back(&mut self, tee: Option<Tee>) {
        if !std::mem::take(&mut self.tee_lent) {
            return;
        }
        if tee.is_none() {
            self.tee_lost = Some(Sequence(self.next));
        }
        self.tee = tee;
    }

    /// Whether a tee once attached has detached, its distillates since lost.
    pub fn tee_lost(&self) -> bool {
        self.tee_lost.is_some()
    }

    /// **The first sequence the tee did not carry**, or none while no tee has
    /// detached: every line below it crossed as the election says, and none
    /// from it on reaches the member in this load.
    pub fn tee_lost_at(&self) -> Option<Sequence> {
        self.tee_lost
    }

    /// **Whether a tee stands now**: the tee attached last has not detached,
    /// per `weaver-coordinator-loop-contract` section 2.2. The write port reads
    /// it after its `state.write`'s submit returns `Ok`, since the recorder
    /// feeds the tee inside a submit that lands, so a tee standing then took
    /// that write whole. A refused submit feeds nothing, so its reading says
    /// nothing of the write. It differs from `!tee_lost()` on a load that
    /// never stood one, where nothing was lost and nothing is taken.
    pub fn tee_standing(&self) -> bool {
        self.tee.is_some()
    }

    /// **The length `event` would render to if submitted next**, newline
    /// included, its sequence the next this recorder would give: the measure
    /// a `loop.ask`'s author picks its forms against [`LOOP_ASK_LINE_BOUND`]
    /// by (`weaver-trace-Spec` section 3), since a refused submission latches
    /// the author's record and cannot be tried again. Submits nothing.
    ///
    /// [`LOOP_ASK_LINE_BOUND`]: crate::LOOP_ASK_LINE_BOUND
    pub fn rendered_len(&self, event: &Event) -> Result<usize, Failure> {
        let mut event = event.clone();
        event.envelope.sequence = Sequence(self.next);
        render(&event).map(|line| line.len())
    }

    /// The four steps of the charter's emit path, in order, always: admit or
    /// refuse, assign the sequence, render once, fan out. The structure lands
    /// first and the return is the acknowledgment; a refusal has no effect on
    /// either sink, so the two cannot disagree about what was admitted.
    ///
    /// The sequence member of the submitted envelope is assigned here - step
    /// two is the recorder's - and the submitted value is overwritten rather
    /// than trusted, since a gapless run-scoped order cannot be authored by
    /// the caller.
    ///
    /// **A submission that lands answers `Ok` whatever the queue holds.**
    /// Pressure was returned here as an `Err` until 2026-08-22, after the
    /// event had reached the working structure and the queue, so a caller
    /// reading it was told the opposite of what happened. The queue's state
    /// is read from [`Recorder::pressure`] instead, and the harness authors
    /// the `fault` in response; this crate authors no event and holds no
    /// event kind.
    ///
    /// **At the queue's full depth a submission blocks**, which is the
    /// deployment's loss bound expressed as backpressure: the high-water
    /// reading warns first, and a terminal write failure frees the block by
    /// discarding. A block is not an answer this returns, so a caller that
    /// never reads the depth meets backpressure as latency rather than as a
    /// value.
    pub fn submit(&mut self, mut event: Event) -> Result<Sequence, Failure> {
        admit(
            &event,
            &self.session,
            &self.run,
            self.turnless_writes,
            self.cleared,
            Sequence(self.next),
        )?;
        if let Some(failure) = self.writer.standing_failure() {
            return Err(failure);
        }
        let sequence = Sequence(self.next);
        event.envelope.sequence = sequence;
        let line = render(&event)?;
        // **A `loop.ask` line stays within its bound**, per
        // `weaver-trace-Spec` section 3: the author picks the forms against
        // [`LOOP_ASK_LINE_BOUND`], and a line past it is refused before it is
        // sequenced, so no record holds a `loop.ask` the forms did not fit.
        if event.envelope.kind == Kind::LoopAsk && line.len() > crate::LOOP_ASK_LINE_BOUND {
            return Err(Failure::RefusedOnSubmit {
                reason: SubmitRefusal::PayloadMalformed,
            });
        }
        self.next += 1;
        if event.envelope.kind == Kind::StateClear {
            self.cleared = true;
        }
        self.structure.append(Record {
            sequence,
            kind: event.envelope.kind,
            turn: event.envelope.turn.clone(),
            line: Line::clone(&line),
        });
        if let Some(tee) = &mut self.tee
            && !tee.feed(&line)
        {
            self.tee = None;
            self.tee_lost = Some(sequence);
        }
        self.writer
            .enqueue(sequence, line, event.envelope.kind == Kind::Unload);
        // **The event has landed and the answer says so**, per
        // `weaver-trace-Spec` section 9 as of 2026-08-22. Pressure was
        // returned here as a `Failure` after this point, so a caller reading
        // that `Err` was told its event had not been recorded when it had,
        // and every caller that discarded the result treated a recorded
        // event as a lost one. What the queue holds is read from
        // `pressure` rather than carried back in place of a sequence.
        Ok(sequence)
    }

    /// The writer's queue depth against the mark at which pressure is
    /// reported, per `weaver-trace-Spec` section 9, and the run's peak depth
    /// (#120, section 6).
    ///
    /// **A property of this recorder rather than of any submission**, so a
    /// caller with no interest in pressure is correct without saying so and
    /// one that wants to throttle asks. That is what keeps the mistake this
    /// replaces unavailable rather than corrected: a return that carried
    /// pressure in place of a sequence could be misread at the next port
    /// anyone adds, and a reading nobody takes changes nothing.
    ///
    /// **This crate reports and never authors.** What the harness does with
    /// the depth is its own, per charter section 2's sole-writer rule, and a
    /// recorder that emitted its own pressure event would have ended that
    /// rule in the act of reporting on it.
    pub fn pressure(&self) -> Pressure {
        self.writer.pressure()
    }

    pub fn structure(&self) -> &WorkingStructure {
        &self.structure
    }

    pub fn boundary(&self) -> Boundary {
        let admitted = self.next.checked_sub(1).map(Sequence);
        self.writer.boundary(admitted)
    }

    /// Empties the queue and returns. At unload the harness calls this before
    /// answering left, so a left answer means everything admitted reached the
    /// sink. At process death nothing drains and the tail is forfeited, which
    /// this crate cannot report because the process reporting it died.
    pub fn drain(&mut self) -> Result<(), Failure> {
        self.writer.wait_drained()
    }

    /// **The drain, bounded by a deadline** (`weaver-trace-Spec` section 7):
    /// as [`Recorder::drain`] where the queue empties by `deadline`, and
    /// otherwise `Expired` naming how many records were still queued, the
    /// wait given up on them. The harness bounds its leave's drain so.
    pub fn drain_by(&mut self, deadline: std::time::Instant) -> Result<Drained, Failure> {
        self.writer.wait_drained_by(deadline)
    }
}

impl Recorder {
    /// **Abandon the writer** (#117; `weaver-trace-Spec` section 7): the
    /// caller's last drain expired, so the records still queued are forfeited
    /// (`weaver-trace-PRD` section 4.2). The writer begins no further record,
    /// and dropping the recorder detaches its thread rather than wait on a
    /// sink that stopped taking writes, so the process can exit. A drain after
    /// it empties by discarding, never by writing.
    pub fn abandon(&mut self) {
        self.writer
            .shared
            .abandoned
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

/// What a bounded drain found at its return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drained {
    /// The queue emptied: everything admitted reached the sink.
    Emptied,
    /// The deadline passed with `queued` records not yet written.
    Expired { queued: usize },
}

/// Admission, step one: the envelope's identity fields bind the event by
/// construction, the required fields are present for the kind, the kind is
/// known by type, and the payload is well-formed octets by `RawValue`
/// construction. What admission may judge is bounded: the interior of a
/// message is the harness's, and a recorder that parsed one would have taken a
/// judgment the charter denies it.
fn admit(
    event: &Event,
    session: &SessionRef,
    run: &RunRef,
    turnless_writes: TurnlessWrites,
    cleared: bool,
    next: Sequence,
) -> Result<(), Failure> {
    let refuse = |reason| Err(Failure::RefusedOnSubmit { reason });
    if event.envelope.session != *session || event.envelope.run != *run {
        // A submission bound to another run's identity is missing this run's:
        // the closest case the contract's vocabulary expresses.
        return refuse(SubmitRefusal::RequiredFieldAbsent {
            field: FieldName("session".to_string()),
        });
    }
    let kind = event.envelope.kind;
    // **A `Seeding` run's turnless `state.write`** is the one exception
    // (`weaver-trace-Spec` section 3): the run's receive admitted it, and no
    // other kind's turn rule moves.
    let seeded_write = kind == Kind::StateWrite
        && (turnless_writes == TurnlessWrites::Admitted
            || (turnless_writes == TurnlessWrites::Tables && cleared));
    // **`turn.path` reads its state for its turn rule**, the one place the rule
    // reads a payload: every state is turned but `answer_dropped`, which is
    // turnless (`weaver-trace-Spec` section 5).
    let dropped = matches!(
        event.payload,
        Some(Payload::TurnPath(TurnPath::AnswerDropped { .. }))
    );
    let required = turn_required(kind) || (kind == Kind::TurnPath && !dropped);
    if required && event.envelope.turn.is_none() && !seeded_write {
        return refuse(SubmitRefusal::RequiredFieldAbsent {
            field: FieldName("turn".to_string()),
        });
    }
    let forbidden = turn_forbidden(kind) || (kind == Kind::TurnPath && dropped);
    if forbidden && event.envelope.turn.is_some() {
        // A run-level event carrying a turn would be a join key the work never
        // held, a false attribution, refused as a malformed submission - the
        // closest case the contract's vocabulary expresses.
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    if !payload_pairing_licensed(kind, event.payload.as_ref()) {
        return match event.payload {
            None => refuse(SubmitRefusal::RequiredFieldAbsent {
                field: FieldName("payload".to_string()),
            }),
            Some(_) => refuse(SubmitRefusal::PayloadMalformed),
        };
    }
    // **A turned recall is the relay's port's alone**, per
    // `weaver-trace-Spec` section 3: a loop's recall asked in a pass carries
    // the pass's turn, and the enter's identity recall and the replay port's
    // whole-session recall stay turnless, so the turnless form keeps its
    // meaning. The verb is what names the port.
    if let (Some(_), Some(Payload::Recall(account))) = (&event.envelope.turn, &event.payload)
        && account.ask.verb != crate::event::RecallVerb::Recall
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **Exactly one form of each stands on a `loop.ask`**, per section 3:
    // the arguments whole or by digest and length, and the value the same.
    if let Some(Payload::LoopAsk(asked)) = &event.payload
        && !asked.forms_hold()
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **A `state.write` holds a key of 1 to 255 bytes and a value within its
    // bound**, per `weaver-trace-Spec` section 3, refused here before the line
    // takes a sequence, so the record holds no write the member could not
    // hold whole. The turn is the fourth refusal, `turn_required`'s above.
    if let Some(Payload::StateWrite(written)) = &event.payload
        && (written.key.is_empty()
            || written.key.len() > crate::event::STATE_WRITE_KEY_BOUND
            || written.value.get().len() > crate::event::STATE_WRITE_VALUE_BOUND)
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **One `state.clear`, in a tables-form `Seeding` run alone, naming the
    // nine in their order or `routes` alone, and `queries` last or not at
    // all** (`weaver-trace-Spec` section 5).
    if let Some(Payload::StateClear(clear)) = &event.payload {
        let mut named: Vec<&str> = clear.tables.iter().map(String::as_str).collect();
        if named.last() == Some(&crate::event::CLEARED_QUERIES) {
            named.pop();
        }
        if turnless_writes != TurnlessWrites::Tables
            || cleared
            || (named != crate::event::CLEARED_TABLES && named != ["routes"])
        {
            return refuse(SubmitRefusal::PayloadMalformed);
        }
    }
    // **An append's values are one object and hold within the write's
    // bound**, as a write's value does (`weaver-trace-Spec` section 3).
    if let Some(Payload::StateAppend(appended)) = &event.payload
        && (appended.values.get().len() > crate::event::STATE_WRITE_VALUE_BOUND
            || !appended.values.get().trim_start().starts_with('{'))
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **A changed or removed row's values and its `before` are one object
    // each, and each holds within that bound** (section 3).
    if let Some(Payload::StateChange(written) | Payload::StateRemove(written)) = &event.payload
        && [&written.values, &written.before].into_iter().any(|row| {
            row.get().len() > crate::event::STATE_WRITE_VALUE_BOUND
                || !row.get().trim_start().starts_with('{')
        })
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **A source in this run is one already recorded, named in record
    // order** (`weaver-trace-Spec` section 3): a state record's
    // `derived_from` naming this run at a sequence at or above the line's own,
    // or this run's references out of record order, is refused before the
    // line takes a sequence. A source in another run is not this recorder's
    // to judge.
    let sources = match &event.payload {
        Some(Payload::StateWrite(written)) => written.derived_from.as_slice(),
        Some(Payload::StateAppend(appended)) => appended.derived_from.as_slice(),
        Some(Payload::StateChange(written) | Payload::StateRemove(written)) => {
            written.derived_from.as_slice()
        }
        _ => &[],
    };
    let mut own = sources
        .iter()
        .filter(|source| source.run == run.0)
        .map(|source| source.sequence);
    let mut previous: Option<Sequence> = None;
    if own.any(|sequence| {
        let out_of_order = previous.is_some_and(|before| sequence < before);
        previous = Some(sequence);
        sequence >= next || out_of_order
    }) {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    // **A match's text and its STE hold within the bound, and a
    // `state_output` match is chained, its `answer_of` present and equal to
    // its `parent`** (section 3), refused before the line takes a sequence.
    if let Some(Payload::Match(matched)) = &event.payload {
        let bound = crate::event::STATE_WRITE_VALUE_BOUND;
        let ste_over = matches!(&matched.translation,
            Some(crate::event::Translation::Ste(ste)) if ste.len() > bound);
        let text_over = matched.text.as_ref().is_some_and(|text| text.len() > bound);
        let unchained = matched.side == crate::event::Side::StateOutput
            && (matched.answer_of.is_none() || matched.answer_of != matched.parent);
        if ste_over || text_over || unchained {
            return refuse(SubmitRefusal::PayloadMalformed);
        }
    }
    // **An `admin.act` payload holds within its bound**, per
    // `weaver-trace-Spec` section 3, refused before the line takes a
    // sequence. The turn is `turn_forbidden`'s above.
    if let Some(Payload::AdminAct(record)) = &event.payload
        && record.get().len() > crate::event::ADMIN_ACT_BOUND
    {
        return refuse(SubmitRefusal::PayloadMalformed);
    }
    Ok(())
}

/// A run-level event belongs to no turn and refuses one; a turn-level kind
/// carries one, never inferred. `fault` may occur inside or outside a turn,
/// so its option stays the caller's fact.
fn turn_forbidden(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Load
            | Kind::Unload
            | Kind::SessionClosed
            | Kind::Elision
            | Kind::MessageRestored
            | Kind::Score
            | Kind::SavePoint
            | Kind::AdminAct
            | Kind::StateClear
            | Kind::ConversationSet
            // **`state.filtered` forbids a turn** (`weaver-trace-Spec`
            // section 5): the harness authors it after a turn's close or in a
            // leave, so a turn on it would stand a record inside a bracket
            // already closed.
            | Kind::StateFiltered
            // A reply ends after its turn's close, and its payload names it.
            | Kind::ReplyEnded
            // The turns fed again are no turns of this run.
            | Kind::ReplayFed
            // A run is set aside at rest, and goes on at rest.
            | Kind::ForkOpened
            | Kind::ForkClosed
    )
}

fn turn_required(kind: Kind) -> bool {
    match kind {
        // The classify pair is turn-optional like `fault`: a classify
        // between turns belongs to no turn, per the charter's adding text.
        Kind::Load
        | Kind::Unload
        | Kind::SessionClosed
        | Kind::Fault
        // A refusal is turn-optional for the fault's reason: an append
        // refused falls inside a turn and a flush or an elision refused
        // falls between them, so the turn is present exactly when the
        // refused ask belonged to one.
        | Kind::Refusal
        // **A flush and a recall are turn-optional** under version 2 of the
        // loop seam (`weaver-trace-Spec` section 3): a loop's, asked in a
        // pass, carries the pass's turn, and loop 0's own flushes and the
        // enter's identity recall carry none. A turned recall is checked
        // against its port at admission; a flush's payload names no port,
        // so its turn is the harness's to set from the relay's port alone.
        | Kind::Flush
        // The elision is asked between turns on the flush's ground, so it
        // belongs to no turn for the flush's reason.
        | Kind::Elision
        | Kind::Recall
        // A restored message is seated at the open, ahead of every turn of
        // the run, so it belongs to none, as the identity prefix does.
        | Kind::MessageRestored
        // A score is the task's verdict at the run's close, between turns.
        | Kind::Score
        // A save point is taken at the leave, before `unload`, or on the
        // operator's demand between turns, so it belongs to none.
        | Kind::SavePoint
        // An admin act ran outside every run's turns, and its record stands
        // directly after `load`, ahead of every turn.
        | Kind::AdminAct
        // **A context is turn-optional** (SCL-4): the load's is written right
        // after `load`, ahead of every turn, and a context a generation makes
        // falls inside that generation's turn.
        | Kind::ModelContext
        | Kind::ClassifyRequest
        | Kind::ClassifyOutput
        // **`message.system` serves two cases and so is turn-optional**, per
        // `weaver-trace-Spec` section 3 as of the prefix act. A system
        // message submitted inside a turn carries that turn as every other
        // message kind does. The seated identity prefix carries none,
        // preceding every turn of the run, and the turn is present exactly
        // when the message belongs to one.
        | Kind::MessageSystem => false,
        Kind::TurnStarted
        | Kind::TurnClosed
        | Kind::MessageUser
        | Kind::MessageAssistant
        | Kind::MessageToolResult
        | Kind::ToolCallStarted
        | Kind::ToolCallCompleted
        | Kind::ToolFiles
        | Kind::ModelRequest
        | Kind::ModelOutput
        | Kind::ModelMeasurement
        // The field is a decode position's, and every decode position
        // belongs to the turn that generated it.
        | Kind::ModelField
        // An unrecovered call is in an emission, and every emission belongs
        // to the turn that drew it.
        | Kind::ModelUnrecoveredCall
        // Every ask of a pass falls inside its turn, and a write's record
        // with it.
        | Kind::LoopAsk
        | Kind::StateWrite
        | Kind::Match
        | Kind::StateAppend
        | Kind::StateChange
        | Kind::StateRemove
        // It names what the turn that opened changed.
        | Kind::ReplayChanged
        // A consult is an ask of a pass, which falls inside its turn.
        | Kind::ConsultRequest
        | Kind::ConsultOutput => true,
        // **`turn.path` takes its rule from its state** in `admit`, and the
        // two run-level kinds of `state-management-spec-15` carry no turn,
        // nor does `state.filtered`, which follows a turn's close.
        // `reply.ended` tells of a turn that is closed.
        Kind::TurnPath
        | Kind::StateClear
        | Kind::ConversationSet
        | Kind::StateFiltered
        | Kind::ReplyEnded
        | Kind::ReplayFed
        | Kind::ForkOpened
        | Kind::ForkClosed => false,
    }
}

/// What the writer's queue holds, whether it has passed the mark, and the
/// highest it has held in the run.
///
/// **Carrying the mark's verdict beside the depth is what keeps the
/// comparison in one place.** A caller deciding for itself whether 769 is
/// pressure would be holding a second copy of a constant this crate owns,
/// and the two would drift the first time the mark moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressure {
    pub queued: usize,
    pub over_mark: bool,
    /// **The run's peak depth** (#120): the highest `queued` reached, never
    /// lowered, which the harness reports at the leave outside the record.
    pub peak: usize,
}

/// The total kind-to-payload mapping, forty-six kinds and forty
/// dispositions, matching charter section 3.1 whole, enforced here because
/// the untagged payload leaves serde unable to. **`load` stopped being
/// payload-free 2026-08-21**: it carries the diagnostic elections of its
/// load, so a record declares the posture it was written in. **`unload`
/// always carries `UnloadClose` as of 2026-10-03**, its cause and, where a
/// member stood, the grant surface read back at the leave, so it left the
/// payload-free set. **`turn.started` carries `TurnStarted` as of
/// 2026-12-02**, the request the turn was handed, so it left the set too,
/// `loop.ask` carries `LoopAsk`, `state.write` carries `StateWrite`,
/// `admin.act` carries `AdminAct`, spliced, the five kinds of
/// `state-management-spec-15` carry their five own, `state.filtered`
/// carries `StateFiltered`, and `state.change` and `state.remove` carry
/// `RowWrite`, each under its own variant, and `reply.ended` carries
/// `ReplyEnded`, `replay.fed` `ReplayFed`, `replay.changed`
/// `ReplayChanged`, and the two consult kinds and the two fork kinds their
/// own. `tool.files` carries `Deferred` as the tool bracket does.
/// This pure shape check grants no recorder admission, sequence or writer access.
/// Converters may reuse it before mapping an event to another record vocabulary.
pub fn payload_pairing_licensed(kind: Kind, payload: Option<&Payload>) -> bool {
    matches!(
        (kind, payload),
        (Kind::SessionClosed, None)
            | (Kind::TurnStarted, Some(Payload::TurnStarted(_)))
            | (Kind::LoopAsk, Some(Payload::LoopAsk(_)))
            | (Kind::StateWrite, Some(Payload::StateWrite(_)))
            | (Kind::AdminAct, Some(Payload::AdminAct(_)))
            | (Kind::Unload, Some(Payload::Unload(_)))
            | (Kind::Load, Some(Payload::Elections(_)))
            | (
                Kind::MessageSystem
                    | Kind::MessageUser
                    | Kind::MessageAssistant
                    | Kind::MessageToolResult
                    | Kind::MessageRestored,
                Some(Payload::Message(_))
            )
            | (Kind::TurnClosed, Some(Payload::TurnClosed(_)))
            | (Kind::Fault, Some(Payload::Fault(_)))
            | (Kind::Flush, Some(Payload::Flush(_)))
            | (Kind::Elision, Some(Payload::Elision(_)))
            | (Kind::Refusal, Some(Payload::Refusal(_)))
            | (Kind::ModelRequest, Some(Payload::ModelRequest(_)))
            | (Kind::ModelOutput, Some(Payload::ModelOutput(_)))
            | (Kind::ModelMeasurement, Some(Payload::ModelMeasurement(_)))
            | (Kind::ModelField, Some(Payload::ModelField(_)))
            | (Kind::ClassifyRequest, Some(Payload::ClassifyRequest(_)))
            | (Kind::ClassifyOutput, Some(Payload::ClassifyOutput(_)))
            | (Kind::Recall, Some(Payload::Recall(_)))
            | (Kind::Score, Some(Payload::Score(_)))
            | (Kind::SavePoint, Some(Payload::SavePoint(_)))
            | (
                Kind::ModelUnrecoveredCall,
                Some(Payload::UnrecoveredCall(_))
            )
            | (Kind::ModelContext, Some(Payload::ModelContext(_)))
            | (Kind::TurnPath, Some(Payload::TurnPath(_)))
            | (Kind::Match, Some(Payload::Match(_)))
            | (Kind::StateClear, Some(Payload::StateClear(_)))
            | (Kind::StateAppend, Some(Payload::StateAppend(_)))
            | (Kind::ConversationSet, Some(Payload::ConversationSet(_)))
            | (Kind::StateFiltered, Some(Payload::StateFiltered(_)))
            | (Kind::StateChange, Some(Payload::StateChange(_)))
            | (Kind::StateRemove, Some(Payload::StateRemove(_)))
            | (Kind::ReplyEnded, Some(Payload::ReplyEnded(_)))
            | (Kind::ReplayFed, Some(Payload::ReplayFed(_)))
            | (Kind::ReplayChanged, Some(Payload::ReplayChanged(_)))
            | (Kind::ConsultRequest, Some(Payload::ConsultRequest(_)))
            | (Kind::ConsultOutput, Some(Payload::ConsultOutput(_)))
            | (Kind::ForkOpened, Some(Payload::ForkOpened(_)))
            | (Kind::ForkClosed, Some(Payload::ForkClosed(_)))
            | (
                Kind::ToolCallStarted | Kind::ToolCallCompleted | Kind::ToolFiles,
                Some(Payload::Deferred(_))
            )
    )
}
