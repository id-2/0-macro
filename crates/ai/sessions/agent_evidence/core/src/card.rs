//! The card: the latest of each fact, all nine groups answered for, and what
//! follows from them.

use rox_uuid::Uuid;
use serde::Serialize;

use crate::chain::Integrity;
use crate::facts::{Actions, Changes, CheckFact, Checks, Decision, Fact, Review, Setup};
use crate::rules::RuleChanges;

#[cfg(test)]
mod test;

/// The groups a card answers for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// The repository and commit the agent started from.
    Source,
    /// Its task and instructions.
    Instructions,
    /// The agent, model and compute.
    Executor,
    /// What it was allowed to reach.
    Access,
    /// What it did.
    Actions,
    /// What it changed.
    Changes,
    /// How that was checked.
    Checks,
    /// Who decided on it.
    Review,
    /// Whether the record is as it was written.
    Integrity,
}

/// Why a group has nothing to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingReason {
    /// Nothing was recorded for this session or result yet.
    NotRecorded,
    /// Rox does not record this group for any session yet.
    NotSupported,
}

/// A group with nothing to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Missing {
    /// The group.
    pub group: Group,
    /// Why.
    pub reason: MissingReason,
}

/// What the evidence amounts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The log was edited, so nothing in it counts.
    Tampered,
    /// There is no result to judge.
    NoResult,
    /// The latest capture has not ended with this result, so there may be a
    /// newer one that nobody has seen.
    Outdated,
    /// A person asked for changes to this result.
    ChangesRequested,
    /// A person approved this result.
    Approved,
    /// The result changed the rules it is judged by, or may have, so its
    /// checks cannot speak for it.
    ReviewRequired,
    /// A check failed.
    ChecksFailed,
    /// A check has not ended.
    ChecksPending,
    /// No check says anything about it.
    Unverified,
    /// Every check ended well.
    ChecksPassed,
}

impl Verdict {
    /// Whether the result may be accepted without a person.
    #[must_use]
    pub const fn auto_approvable(self) -> bool {
        matches!(self, Self::ChecksPassed)
    }
}

/// Everything recorded about a session's latest result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Instructions and executor.
    pub setup: Option<Setup>,
    /// The result, with the source it started from.
    pub changes: Option<Changes>,
    /// What the agent did.
    pub actions: Option<Actions>,
    /// The checks of the result's head commit.
    pub checks: Option<Checks>,
    /// The latest decision on this result.
    pub review: Option<Review>,
    /// Whether the log verifies; `None` when nothing was logged.
    pub integrity: Option<Integrity>,
    /// Every group with nothing to show.
    pub missing: Vec<Missing>,
    /// What it amounts to.
    pub verdict: Verdict,
}

impl Card {
    /// The card of a log that verified as `integrity` and holds `facts`.
    /// `latest` is the session's latest result, when that is known.
    #[must_use]
    pub fn new(integrity: Integrity, facts: Vec<Fact>, latest: Option<Uuid>) -> Self {
        let logged = !facts.is_empty() || integrity != Integrity::Intact;
        let (mut setup, mut changes, mut actions) = (None, None, None);
        let (mut checks, mut reviews) = (None, Vec::new());
        for fact in facts {
            match fact {
                Fact::Setup(fact) => setup = Some(fact),
                Fact::Changes(fact) => changes = Some(fact),
                Fact::Actions(fact) => actions = Some(fact),
                Fact::Checks(fact) => checks = Some(fact),
                Fact::Review(fact) => reviews.push(fact),
            }
        }
        // Checks and decisions speak for the result they were made on only.
        let checks = checks.filter(|checks: &Checks| {
            changes.as_ref().is_some_and(|changes: &Changes| {
                changes.repository.as_ref() == Some(&checks.repository)
                    && changes.head_sha.as_ref() == Some(&checks.head_sha)
            })
        });
        let result = changes.as_ref().map(|changes| changes.changeset_id);
        let review = reviews
            .into_iter()
            .rfind(|review: &Review| Some(review.changeset_id) == result);

        let not_recorded = |group, present: bool| {
            (!present).then_some(Missing {
                group,
                reason: MissingReason::NotRecorded,
            })
        };
        let has_base = changes
            .as_ref()
            .is_some_and(|changes| changes.base_sha.is_some());
        let has_instructions = setup.as_ref().is_some_and(|setup: &Setup| {
            setup.instructions_sha256.is_some() || setup.task_id.is_some()
        });
        let missing = [
            not_recorded(Group::Source, has_base),
            not_recorded(Group::Instructions, has_instructions),
            not_recorded(Group::Executor, setup.is_some()),
            Some(Missing {
                group: Group::Access,
                reason: MissingReason::NotSupported,
            }),
            not_recorded(Group::Actions, actions.is_some()),
            not_recorded(Group::Changes, changes.is_some()),
            not_recorded(Group::Checks, checks.is_some()),
            not_recorded(Group::Review, review.is_some()),
            not_recorded(Group::Integrity, logged),
        ]
        .into_iter()
        .flatten()
        .collect();

        let verdict = verdict(
            integrity,
            changes.as_ref(),
            latest,
            checks.as_ref(),
            review.as_ref(),
        );
        Self {
            setup,
            changes,
            actions,
            checks,
            review,
            integrity: logged.then_some(integrity),
            missing,
            verdict,
        }
    }
}

fn verdict(
    integrity: Integrity,
    changes: Option<&Changes>,
    latest: Option<Uuid>,
    checks: Option<&Checks>,
    review: Option<&Review>,
) -> Verdict {
    if integrity != Integrity::Intact {
        return Verdict::Tampered;
    }
    let Some(changes) = changes else {
        return Verdict::NoResult;
    };
    if latest != Some(changes.changeset_id) {
        return Verdict::Outdated;
    }
    match review.map(|review| review.decision) {
        Some(Decision::Approved) => return Verdict::Approved,
        Some(Decision::ChangesRequested) => return Verdict::ChangesRequested,
        None => {}
    }
    if changes.rules != RuleChanges::Unchanged {
        return Verdict::ReviewRequired;
    }
    let runs = checks.map_or(&[][..], |checks| &checks.runs);
    if runs.iter().any(failed) {
        Verdict::ChecksFailed
    } else if runs.iter().any(|run| run.conclusion.is_none()) {
        Verdict::ChecksPending
    } else if runs.iter().any(succeeded) {
        Verdict::ChecksPassed
    } else {
        Verdict::Unverified
    }
}

fn succeeded(run: &CheckFact) -> bool {
    run.conclusion.as_deref() == Some("success")
}

/// Anything GitHub may add later counts as a failure, not as a pass.
fn failed(run: &CheckFact) -> bool {
    run.conclusion
        .as_deref()
        .is_some_and(|conclusion| !matches!(conclusion, "success" | "neutral" | "skipped"))
}
