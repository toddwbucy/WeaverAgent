//! **What the operator's trace filter rules did**, per `weaver-state-Spec`
//! section 4 (`state-management-spec-16` TF-RUN and TF-RECORD): the outcome of
//! a rule on one line, and the member's holding of the outcomes between two
//! `filtered` asks. The engine runs the rules as it lands a line and answers
//! what each did; the holding numbers them and keeps them until an ask says
//! the harness recorded them. Nothing here reads a rule or a store.

use std::collections::VecDeque;

/// **The outcomes held between two asks**, 1024 not yet acknowledged
/// (`state-management-spec-16` TF-BOUND): a bound on what is held and not per
/// run. Past it the holding names a gap.
pub const FILTER_OUTCOME_BOUND: usize = 1024;

/// **The bound on every rule table's copied values together**, 268,435,456
/// bytes of their spellings (`state-management-spec-16` TF-BOUND): a row that
/// would pass it is refused `tables-full`, so the rules' rows cannot exhaust
/// the member's memory.
pub const RULE_TABLES_BOUND: u64 = 268_435_456;

/// **The bound on one rule row's copied values**, 61,440 bytes of their JSON
/// spellings as carried, the `STATE_WRITE_VALUE_BOUND` of
/// `state-management-spec-16` TF-BOUND: a row past it is refused
/// `row-too-large`.
pub const RULE_ROW_BOUND: usize = weaver_types::write_grammar::WRITTEN_BOUND;

/// **Why a rule's row was refused** (`weaver-state-Spec` section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleRefusal {
    /// A copied value its column's type does not take.
    TypeMismatch,
    /// A required column whose member the line does not hold.
    MissingMember,
    /// The row's copied values past [`RULE_ROW_BOUND`], or a copied member
    /// the tee left out for size (`Distillate::left_out`).
    RowTooLarge,
    /// The row would take the rules' tables past [`RULE_TABLES_BOUND`].
    TablesFull,
    /// The table refused the row for a constraint.
    LandingRefused,
}

impl RuleRefusal {
    /// The reason as the `filtered` answer and the record spell it.
    pub fn spelled(self) -> &'static str {
        match self {
            RuleRefusal::TypeMismatch => "type-mismatch",
            RuleRefusal::MissingMember => "missing-member",
            RuleRefusal::RowTooLarge => "row-too-large",
            RuleRefusal::TablesFull => "tables-full",
            RuleRefusal::LandingRefused => "landing-refused",
        }
    }
}

/// **What one matched rule did on one line**: the row it landed, by the key
/// the store assigned, or why its row was refused. A rule whose kind or
/// conditions the line does not meet has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLanding {
    pub rule: String,
    pub result: Result<i64, RuleRefusal>,
}

/// One outcome as the holding keeps it, numbered in its run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    n: u64,
    sequence: u64,
    landing: RuleLanding,
}

/// **The outcomes the holding could not hold**, one contiguous run of
/// numbers: the numbers and the event sequences of the first and the last,
/// and how many landed and how many were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Gap {
    from_n: u64,
    through_n: u64,
    from_sequence: u64,
    through_sequence: u64,
    landed: u64,
    refused: u64,
}

/// **An outcome not held joins a gap**, opening one where none stands.
fn widen(gap: &mut Option<Gap>, outcome: &Outcome) {
    let landed = u64::from(outcome.landing.result.is_ok());
    let gap = gap.get_or_insert(Gap {
        from_n: outcome.n,
        through_n: outcome.n,
        from_sequence: outcome.sequence,
        through_sequence: outcome.sequence,
        landed: 0,
        refused: 0,
    });
    gap.through_n = outcome.n;
    gap.through_sequence = outcome.sequence;
    gap.landed += landed;
    gap.refused += 1 - landed;
}

/// **The member's holding of the rules' outcomes** (`weaver-state-Spec`
/// section 4, `state-management-spec-16` TF-RECORD): each outcome numbered
/// from 1 in its run in landing order, at most [`FILTER_OUTCOME_BOUND`] held,
/// one gap past that, and `through`, the highest sequence landed in the run.
/// An outcome leaves only once an ask acknowledges its number.
#[derive(Debug, Default)]
pub struct RuleHolding {
    /// The run whose lines land here, `None` before the first. A member
    /// serves one load and a load is one run; a line of another run starts
    /// the numbers again, since they count a run's outcomes.
    run: Option<String>,
    /// The last number given in the run, 0 before the first.
    numbered: u64,
    /// The outcomes held, in number order.
    held: VecDeque<Outcome>,
    /// The gap the last answer named, which grows no more: the harness may
    /// have recorded it, and an outcome is recorded at most once.
    gap: Option<Gap>,
    /// The gap opened since the last answer, after every outcome held.
    opened: Option<Gap>,
    /// The highest sequence landed in the run, a line of any kind.
    through: u64,
}

impl RuleHolding {
    /// **One line landed**: `through` moves to it, whatever its kind, and
    /// each rule's outcome on it is numbered and held. Called for a landing
    /// that committed and for no other, so a store that failed under a line
    /// records nothing of it.
    pub fn landed(&mut self, run: &str, sequence: u64, landings: Vec<RuleLanding>) {
        if self.run.as_deref() != Some(run) {
            *self = RuleHolding {
                run: Some(run.to_string()),
                ..RuleHolding::default()
            };
        }
        self.through = self.through.max(sequence);
        for landing in landings {
            self.numbered += 1;
            let outcome = Outcome {
                n: self.numbered,
                sequence,
                landing,
            };
            if self.opened.is_none() && self.held.len() < FILTER_OUTCOME_BOUND {
                self.held.push_back(outcome);
            } else {
                widen(&mut self.opened, &outcome);
            }
        }
    }

    /// **One gap at an answer**: the one opened since the last answer stands
    /// alone where the ask acknowledged the one before it. Where it did not,
    /// that answer was never recorded, so the two gaps join, and the outcomes
    /// held between them with them, one contiguous run of numbers.
    fn join_gaps(&mut self) {
        let Some(opened) = self.opened.take() else {
            return;
        };
        let Some(standing) = self.gap else {
            self.gap = Some(opened);
            return;
        };
        let first = self
            .held
            .partition_point(|held| held.n <= standing.through_n);
        for held in self.held.split_off(first) {
            widen(&mut self.gap, &held);
        }
        if let Some(gap) = &mut self.gap {
            gap.through_n = opened.through_n;
            gap.through_sequence = opened.through_sequence;
            gap.landed += opened.landed;
            gap.refused += opened.refused;
        }
    }

    /// **The `filtered` ask's answer**, one line without its line feed
    /// (`weaver-coordinator-state-contract` section 2): every outcome numbered
    /// `acknowledged` or lower is dropped first, and the gap whose last number
    /// is, then every outcome still held is answered in number order, and the
    /// gap where one stands. Nothing leaves for being answered. An ask naming
    /// a run this holding has landed no line of drops nothing and answers its
    /// ordinal and no outcome.
    pub fn answer(&mut self, run: &str, ordinal: u64, acknowledged: u64) -> String {
        if self.run.as_deref() != Some(run) {
            return format!(
                "{{\"answer\":{{\"filtered\":{{\"ordinal\":{ordinal},\"outcomes\":[]}}}}}}"
            );
        }
        while self.held.front().is_some_and(|held| held.n <= acknowledged) {
            self.held.pop_front();
        }
        self.gap = self.gap.filter(|gap| gap.through_n > acknowledged);
        self.join_gaps();
        let outcomes: Vec<String> = self
            .held
            .iter()
            .map(|held| {
                let result = match held.landing.result {
                    Ok(row) => format!("\"row\":{row}"),
                    Err(refusal) => format!("\"refused\":\"{}\"", refusal.spelled()),
                };
                format!(
                    "{{\"n\":{},\"sequence\":{},\"rule\":{},{result}}}",
                    held.n,
                    held.sequence,
                    serde_json::json!(held.landing.rule)
                )
            })
            .collect();
        let gap = self.gap.map_or_else(String::new, |gap| {
            format!(
                concat!(
                    ",\"gap\":{{\"from_n\":{},\"through_n\":{},\"from_sequence\":{},",
                    "\"through_sequence\":{},\"landed\":{},\"refused\":{}}}"
                ),
                gap.from_n,
                gap.through_n,
                gap.from_sequence,
                gap.through_sequence,
                gap.landed,
                gap.refused
            )
        });
        format!(
            "{{\"answer\":{{\"filtered\":{{\"ordinal\":{ordinal},\"through\":{},\"outcomes\":[{}]{gap}}}}}}}",
            self.through,
            outcomes.join(",")
        )
    }
}

#[cfg(test)]
mod tests;
