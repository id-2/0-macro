//! State transitions for onboarding with a user's own AI client.

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumString};
use utoipa::ToSchema;

#[cfg(test)]
mod test;

/// Idle enrollment runs stop accepting agent writes until the person reopens them.
pub const INACTIVITY: TimeDelta = TimeDelta::hours(24);

/// The two-line introduction shared by the MCP prompts.
pub const ONBOARDING_PROMPT: &str = "Help me set up Rox with the onboarding tools: start or resume setup and follow its next step.\nAsk before importing my data; use only what I approve, and never copy passwords, tokens, or other secrets.";

/// How the user selected or connected their AI client.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Eq,
    PartialEq,
    Serialize,
    Deserialize,
    ToSchema,
    AsRefStr,
    EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[schema(as = AgentOnboardingClient)]
pub enum Client {
    /// Claude.
    Claude,
    /// ChatGPT.
    #[serde(rename = "chatgpt")]
    #[strum(serialize = "chatgpt")]
    ChatGpt,
    /// Cursor.
    Cursor,
    /// Command-line MCP client.
    Cli,
    /// Another or unknown MCP client.
    #[default]
    Other,
}

impl Client {
    /// Recognize a normalized label without guessing what an unknown client can do.
    pub fn from_label(label: &str) -> Self {
        label.to_ascii_lowercase().parse().unwrap_or_default()
    }

    /// Default to a cloud flow unless the selected client implies local file access.
    pub fn default_capability(self) -> Capability {
        match self {
            Self::Cursor | Self::Cli => Capability::Local,
            _ => Capability::Cloud,
        }
    }
}

/// Whether the client can read approved files on the user's machine.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, ToSchema, AsRefStr, EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[schema(as = AgentOnboardingCapability)]
pub enum Capability {
    /// Can offer direct import from local files.
    Local,
    /// Can import only supplied data; offer an optional browser export upload.
    Cloud,
}

/// State of the user's current enrollment.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, ToSchema, AsRefStr, EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[schema(as = AgentOnboardingRunState)]
pub enum RunState {
    /// Waiting for a connection and an agent to start.
    Waiting,
    /// In progress.
    Active,
    /// Finished, but still eligible for rollback.
    Complete,
    /// Import undone; a new run may start.
    RolledBack,
}

/// A setup milestone presented in the window or to the agent.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, ToSchema, AsRefStr, EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[schema(as = AgentOnboardingStep)]
pub enum Step {
    /// Connect a trusted MCP client.
    Connect,
    /// Ask the agent to start the run.
    Prompt,
    /// Import or skip explicit memory.
    Memory,
    /// Import or skip past sessions.
    History,
    /// Request or skip integrations.
    Connections,
    /// Create or skip starter workspace items.
    Workspace,
    /// Finish the run.
    Complete,
}

/// Ordered import milestones, each explicitly completed or skipped.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentOnboardingAdvanceStep)]
pub enum AdvanceStep {
    /// Complete the memory step.
    Memory,
    /// Complete the history step.
    History,
    /// Complete the connections step.
    Connections,
    /// Complete the starter workspace step.
    Workspace,
    /// Complete the run.
    Complete,
}

impl From<AdvanceStep> for Step {
    fn from(step: AdvanceStep) -> Self {
        match step {
            AdvanceStep::Memory => Self::Memory,
            AdvanceStep::History => Self::History,
            AdvanceStep::Connections => Self::Connections,
            AdvanceStep::Workspace => Self::Workspace,
            AdvanceStep::Complete => Self::Complete,
        }
    }
}

const STEPS: [Step; 5] = [
    Step::Memory,
    Step::History,
    Step::Connections,
    Step::Workspace,
    Step::Complete,
];

/// State loaded under the same lock as modifications to the run.
#[derive(Debug)]
pub struct Run {
    /// Stable authenticated owner, not taken from the request body.
    pub owner: String,
    /// Selected client: once active, this is the attribution of imported items.
    pub client: Client,
    /// Local or cloud guidance for this run.
    pub capability: Capability,
    /// Persisted lifecycle state.
    pub state: RunState,
    /// Completed milestones, in their order of execution.
    pub steps: Vec<Step>,
    /// Last accepted activity; polling never updates it.
    pub updated_at: DateTime<Utc>,
    /// An owner requested rollback; further agent writes must fail closed.
    pub rollback_started_at: Option<DateTime<Utc>>,
}

/// A rejected state transition.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub enum RunError {
    /// No run visible to the authenticated owner.
    #[error("Onboarding run not found")]
    NotFound,
    /// The account owner must explicitly reopen an expired run.
    #[error("Reopen this onboarding run in Rox before continuing")]
    Expired,
    /// Rollback is outstanding and intake remains closed.
    #[error("Onboarding rollback is in progress")]
    RollbackInProgress,
    /// The run is waiting or already closed.
    #[error("Onboarding run is not active")]
    NotActive,
    /// A previous step must be completed or explicitly skipped.
    #[error("Complete or skip the earlier onboarding step first")]
    OutOfOrder,
    /// An admitted background import has not finished yet.
    #[error("Wait for the chat export import to finish before completing onboarding")]
    UploadInProgress,
    /// A workspace write is awaiting acknowledgment or retry.
    #[error("Resolve the pending workspace import before continuing")]
    WorkspaceInProgress,
}

impl Run {
    /// Create a pending run with a stable client selection.
    pub fn pending(
        owner: String,
        client: Client,
        capability: Capability,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            owner,
            client,
            capability,
            state: RunState::Waiting,
            steps: Vec::new(),
            updated_at: now,
            rollback_started_at: None,
        }
    }

    /// Whether agent activity has timed out. Completed runs remain visible for rollback.
    pub fn expired(&self, now: DateTime<Utc>) -> bool {
        matches!(self.state, RunState::Waiting | RunState::Active)
            && now - self.updated_at >= INACTIVITY
    }

    /// Update a pending selection (Rox window) or start after a verified connection (agent).
    /// Returns true when the phase or attribution changed.
    pub fn start(
        &mut self,
        connected: bool,
        agent: bool,
        client: Option<Client>,
        capability: Option<Capability>,
    ) -> bool {
        if self.state != RunState::Waiting {
            return false;
        }
        let before = (self.client, self.capability);
        if !agent {
            if let Some(client) = client.filter(|client| *client != self.client) {
                self.client = client;
                self.capability = client.default_capability();
            }
            if let Some(capability) = capability {
                self.capability = capability;
            }
        }
        if connected && agent {
            self.steps.extend([Step::Connect, Step::Prompt]);
            self.state = RunState::Active;
            return true;
        }
        before != (self.client, self.capability)
    }

    /// Milestones visible to the caller, including a projected pending connection.
    pub fn completed_steps(&self, connected: bool) -> &[Step] {
        if self.state == RunState::Waiting && connected {
            &[Step::Connect]
        } else {
            &self.steps
        }
    }

    /// Determine the next step; callers suppress it during expiry or rollback.
    pub fn next_step(&self, connected: bool) -> Option<Step> {
        match self.state {
            RunState::Waiting if connected => Some(Step::Prompt),
            RunState::Waiting => Some(Step::Connect),
            RunState::Active => STEPS
                .iter()
                .copied()
                .find(|step| !self.steps.contains(step)),
            RunState::Complete | RunState::RolledBack => None,
        }
    }

    /// Check ownership and that a transaction can still write to the run.
    pub fn require_active(&self, owner: &str, now: DateTime<Utc>) -> Result<(), RunError> {
        self.require_owner(owner)?;
        if self.rollback_started_at.is_some() {
            return Err(RunError::RollbackInProgress);
        }
        if self.expired(now) {
            return Err(RunError::Expired);
        }
        if self.state != RunState::Active {
            return Err(RunError::NotActive);
        }
        Ok(())
    }

    fn require_owner(&self, owner: &str) -> Result<(), RunError> {
        if self.owner != owner {
            return Err(RunError::NotFound);
        }
        Ok(())
    }

    /// Complete or skip the next step. A retry of a completed step is a no-op.
    pub fn advance(
        &mut self,
        owner: &str,
        step: AdvanceStep,
        now: DateTime<Utc>,
    ) -> Result<bool, RunError> {
        self.require_owner(owner)?;
        let step = Step::from(step);
        if self.state == RunState::Complete
            && self.rollback_started_at.is_none()
            && self.steps.contains(&step)
        {
            return Ok(false);
        }
        self.require_active(owner, now)?;
        if self.steps.contains(&step) {
            return Ok(false);
        }
        if self.next_step(true) != Some(step) {
            return Err(RunError::OutOfOrder);
        }
        self.steps.push(step);
        self.updated_at = now;
        if step == Step::Complete {
            self.state = RunState::Complete;
        }
        Ok(true)
    }
}
