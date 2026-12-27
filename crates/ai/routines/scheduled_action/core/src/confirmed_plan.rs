//! Running the exact two-step plan a routine's owner confirmed, once.
//!
//! The plan is the routine's own program: code whose output its agent then
//! reads. The owner is shown it with its version and a fresh confirmation id,
//! and confirms both. The run is the routine's ordinary run by hand, so its
//! payer, admission, steps and history are the same; only what it is recorded
//! under differs ([`crate::run_lifecycle::RunKey::Confirmed`]). Code that no
//! longer checks is refused instead of rewritten for the run.

use anyhow::Result;
use routine_program::{RoutineProgram, Step};
use rox_uuid::{Uuid, generate_uuid_v7};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::dry_run::DefinitionDigest;
use super::models::{ActionPolicyError, ScheduledAction};

#[cfg(test)]
mod test;

/// Which definition of a routine a plan is: it changes with the routine's task
/// or trigger. Opaque to clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct PlanVersion(String);

/// What a routine would do if its owner confirmed it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct RoutinePlan {
    /// Confirming names this version; a routine changed since is refused.
    pub version: PlanVersion,
    /// Names the confirmation this plan asks for. It starts one run, however
    /// often it is sent.
    pub confirmation_id: Uuid,
    /// The code, whose output the agent reads.
    pub first: PlannedCode,
    /// The agent, which starts only once the code succeeded.
    pub second: PlannedAgent,
}

/// A plan's first step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PlannedCode {
    pub title: String,
    pub summary: String,
    pub source: String,
}

/// A plan's second step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct PlannedAgent {
    pub instructions: String,
}

/// The owner's confirmation of a [`RoutinePlan`], with the values it had.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRoutinePlan {
    pub version: PlanVersion,
    pub confirmation_id: Uuid,
}

impl RoutinePlan {
    /// The plan of `action`, under a new confirmation id. Refused unless it is
    /// code followed by an agent, in a routine that is off: one that is on
    /// also starts by itself, which nobody confirmed.
    pub(crate) fn of(action: &ScheduledAction) -> Result<Self> {
        if action.enabled {
            return Err(ActionPolicyError::PlanOfActiveRoutine.into());
        }
        let program = RoutineProgram::from_task(&action.task)
            .map_err(|_| ActionPolicyError::PlanUnsupported)?;
        let [Step::Code(code), Step::Agent(agent)] = program.steps.as_slice() else {
            return Err(ActionPolicyError::PlanUnsupported.into());
        };
        Ok(Self {
            version: PlanVersion(DefinitionDigest::of(&action.task, &action.trigger)?.to_string()),
            confirmation_id: generate_uuid_v7(),
            first: PlannedCode {
                title: code.title.clone(),
                summary: code.summary.clone(),
                source: code.source.clone(),
            },
            second: PlannedAgent {
                instructions: agent.instructions.clone(),
            },
        })
    }
}

impl ConfirmRoutinePlan {
    /// Whether `action` still is what was confirmed. The claim is fenced to
    /// the revision of `action`, so an edit after this check starts nothing.
    pub(crate) fn check(&self, action: &ScheduledAction) -> Result<()> {
        if RoutinePlan::of(action)?.version != self.version {
            return Err(ActionPolicyError::PlanChanged.into());
        }
        Ok(())
    }
}
