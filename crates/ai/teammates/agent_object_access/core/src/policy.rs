//! The one decision: may an agent do this with this object now?
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::models::{
    AccessLevel, AgentDefault, Decision, DenyReason, FragmentSelector, Grant, Need,
};

#[cfg(test)]
mod test;

/// One thing the agent holds on the object: the standing level (the
/// object's untasked grant, else the kind's default, else
/// [`AccessLevel::CURRENT_BEHAVIOUR`]) or a grant for a task.
struct Holding<'a> {
    level: AccessLevel,
    fragment: Option<&'a FragmentSelector>,
    external_model: bool,
}

impl Holding<'_> {
    /// Whether this holding alone lets the agent read `fragment` (`None`:
    /// all of the content).
    fn reads(&self, fragment: Option<&FragmentSelector>) -> bool {
        self.level >= AccessLevel::ReadContent
            || match (self.fragment, fragment) {
                (Some(granted), Some(wanted)) => {
                    self.level == AccessLevel::ReadFragment && granted.covers(wanted)
                }
                _ => false,
            }
    }

    fn allows(&self, need: &Need) -> bool {
        match need {
            Need::Discover => self.level >= AccessLevel::Discover,
            Need::ReadMetadata => self.level >= AccessLevel::ReadMetadata,
            Need::ReadFragment(fragment) => self.reads(Some(fragment)),
            Need::ReadContent => self.reads(None),
            Need::Modify => self.level >= AccessLevel::Modify,
            Need::ExternalModel(fragment) => self.external_model && self.reads(fragment.as_ref()),
        }
    }

    /// As [`Self::allows`], ignoring the external model flag: whether the
    /// refusal is only about where the content would go.
    fn allows_reading(&self, need: &Need) -> bool {
        match need {
            Need::ExternalModel(fragment) => self.reads(fragment.as_ref()),
            other => self.allows(other),
        }
    }
}

impl<'a> From<&'a Grant> for Holding<'a> {
    fn from(grant: &'a Grant) -> Self {
        Self {
            level: grant.level,
            fragment: grant.fragment.as_ref(),
            external_model: grant.external_model,
        }
    }
}

/// Decide `need` for an agent working on `task` (if any) at `now`, given the
/// person's default for the object's kind and the agent's grants on the
/// object. Grants for other objects must not be passed.
pub fn decide(
    default: Option<&AgentDefault>,
    grants: &[Grant],
    task: Option<Uuid>,
    need: &Need,
    now: DateTime<Utc>,
) -> Decision {
    let untasked = grants
        .iter()
        .find(|grant| grant.is_live(now) && grant.task.is_none());
    let standing = untasked.map_or_else(
        || match default {
            Some(default) => Holding {
                level: default.level,
                fragment: None,
                external_model: default.external_model,
            },
            None => Holding {
                level: AccessLevel::CURRENT_BEHAVIOUR,
                fragment: None,
                external_model: true,
            },
        },
        Holding::from,
    );

    if standing.allows(need) {
        return Decision::Allow;
    }
    match decide_approved(grants, task, need, now) {
        Decision::Deny(_) if standing.allows_reading(need) => {
            Decision::Deny(DenyReason::ExternalModel)
        }
        decision => decision,
    }
}

/// As [`decide`], from the grants for a task alone: may an agent working on
/// `task` read what the person approved for it? The standing level has no say:
/// it covers only what is already shared with the agent, and while the person
/// set none it is all content, which would outlive the approval.
pub fn decide_approved(
    grants: &[Grant],
    task: Option<Uuid>,
    need: &Need,
    now: DateTime<Utc>,
) -> Decision {
    let tasked = || {
        grants
            .iter()
            .filter(move |grant| grant.is_live(now) && grant.task.is_some())
    };
    let for_task = || {
        tasked()
            .filter(move |grant| grant.task == task)
            .map(Holding::from)
    };

    if for_task().any(|holding| holding.allows(need)) {
        Decision::Allow
    } else if for_task().any(|holding| holding.allows_reading(need)) {
        Decision::Deny(DenyReason::ExternalModel)
    } else if tasked().any(|grant| Holding::from(grant).allows_reading(need)) {
        Decision::Deny(DenyReason::OutsideTask)
    } else {
        Decision::Deny(DenyReason::BelowLevel)
    }
}
