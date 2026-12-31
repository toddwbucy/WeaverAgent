//! What the operator's rules landed, recorded by the harness
//! (`state-management-spec-16` TF-RECORD, `weaver-coordinator-Spec` section 4).
//!
//! The rules run in the state member as it lands each distillate. This module
//! asks the member what they did, after a serving turn and once in a leave,
//! and authors `state.filtered` from the answer. It holds the harness's side
//! of the ask's state table: between calls the run is Idle, or Lost for good
//! once the tee has detached.

use weaver_trace::{Kind, Payload, Sequence, StateFiltered, Subsystem};

use crate::authorship::Author;
use crate::record::{Record, RecordFailure};
use crate::state::{FilteredAnswer, StateSeam};

/// **The run's place in the ask's state table**, from the enter to the leave.
#[derive(Debug, Default)]
pub(crate) struct Filtered {
    /// The last ask's ordinal in the run, 0 before the first.
    asked: u64,
    /// The highest outcome number a record the recorder accepted names, 0 for
    /// none: what the next ask acknowledges.
    acknowledged: u64,
    /// The `through` of the last record that carried one.
    through: Option<Sequence>,
    /// The tee's loss is recorded, and no ask follows in this load.
    lost: bool,
}

impl Filtered {
    /// **One ask and what it leaves on the record.** Idle asks while the tee
    /// stands, then an answer authors what is new in it and a miss authors
    /// `unanswered`. A tee that had detached before the ask, or that detached
    /// as this record crossed it, is recorded once, and nothing after it.
    ///
    /// `room` says whether the record may take one line more: a leave passes
    /// the queue's room, so a stalled sink holds no leave here, and a turn's
    /// call waits on the writer as any record does. An authoring that fails
    /// latches the record (#116), which the caller's own reader meets.
    pub(crate) fn record(
        &mut self,
        run: &str,
        seam: Option<&mut StateSeam>,
        author: &Author,
        recorder: &mut Record,
        room: impl Fn(&Record) -> bool,
    ) {
        if self.lost || recorder.failed() {
            return;
        }
        if recorder.tee_standing()
            && let Some(seam) = seam
            && room(recorder)
        {
            self.asked += 1;
            let authored = match seam.ask_filtered(run, self.asked, self.acknowledged) {
                Some(answer) => self.read(answer, author, recorder),
                None => submit(
                    StateFiltered {
                        unanswered: true,
                        ..StateFiltered::default()
                    },
                    author,
                    recorder,
                ),
            };
            if authored.is_err() {
                return;
            }
        }
        let lost_at = recorder
            .serving()
            .and_then(weaver_trace::Recorder::tee_lost_at);
        if lost_at.is_some() && room(recorder) {
            self.lost = submit(
                StateFiltered {
                    tee_lost_at: lost_at,
                    ..StateFiltered::default()
                },
                author,
                recorder,
            )
            .is_ok();
        }
    }

    /// **An answer to this ask**: one record of the outcomes numbered above
    /// `acknowledged`, the gap where its last number is above it, and
    /// `through`; none where all three are recorded already. `acknowledged`
    /// moves only once the recorder has accepted the record, so no outcome is
    /// dropped by the member before it is recorded.
    fn read(
        &mut self,
        answer: FilteredAnswer,
        author: &Author,
        recorder: &mut Record,
    ) -> Result<(), RecordFailure> {
        let held = self.acknowledged;
        let mut outcomes = answer.outcomes;
        outcomes.retain(|outcome| outcome.n > held);
        let gap = answer.gap.filter(|gap| gap.through_n > held);
        let moved = answer.through.is_some() && answer.through != self.through;
        if outcomes.is_empty() && gap.is_none() && !moved {
            return Ok(());
        }
        let named = outcomes
            .iter()
            .map(|outcome| outcome.n)
            .chain(gap.as_ref().map(|gap| gap.through_n))
            .fold(held, u64::max);
        submit(
            StateFiltered {
                through: answer.through,
                outcomes,
                gap,
                ..StateFiltered::default()
            },
            author,
            recorder,
        )?;
        self.acknowledged = named;
        self.through = answer.through.or(self.through);
        Ok(())
    }
}

/// One turnless `state.filtered`, the harness's.
fn submit(
    filtered: StateFiltered,
    author: &Author,
    recorder: &mut Record,
) -> Result<(), RecordFailure> {
    author
        .author(
            recorder,
            Kind::StateFiltered,
            Subsystem::Coordinator,
            None,
            Some(Payload::StateFiltered(filtered)),
        )
        .map(|_| ())
}

#[cfg(test)]
mod tests;
