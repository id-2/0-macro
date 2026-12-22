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
    let live = || grants.iter().filter(move |grant| grant.is_live(now));
    let standing = live().find(|grant| grant.task.is_none()).map_or_else(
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
    let for_task = || {
        live()
            .filter(move |grant| grant.task.is_some() && grant.task == task)
            .map(Holding::from)
    };

    if standing.allows(need) || for_task().any(|holding| holding.allows(need)) {
        return Decision::Allow;
    }
    if standing.allows_reading(need) || for_task().any(|holding| holding.allows_reading(need)) {
        return Decision::Deny(DenyReason::ExternalModel);
    }
    let other_task = live()
        .filter(|grant| grant.task.is_some() && grant.task != task)
        .any(|grant| Holding::from(grant).allows_reading(need));
    if other_task {
        Decision::Deny(DenyReason::OutsideTask)
    } else {
        Decision::Deny(DenyReason::BelowLevel)
    }
}
