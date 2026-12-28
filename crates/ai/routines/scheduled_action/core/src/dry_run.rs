//! Trying a bot's routine out: a run that does all of its work and sends
//! nothing.
//!
//! What a trial would do outside Rox is kept as drafts. The one an owner
//! starts themselves lets them switch the routine on, for exactly the task and
//! trigger it ran ([`DefinitionDigest`]), and switching it on allows what the
//! drafts show.

use std::sync::Arc;

use anyhow::Result;
use bot_id::BotId;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use super::code_check::without_check;
use super::event_runs::{
    AuthorizedEventRun, CurrentOwnerAccess, EventActionConfiguration, PendingEventRun,
};
use super::event_trigger::{ActionTrigger, EventReference};
use super::models::ScheduledAction;
use super::run_lifecycle::RunStatus;
use super::sponsorship::canonicalize_json;

#[cfg(test)]
mod test;

/// What a routine does and when: the hash of its task and trigger. Its name,
/// priority and its bot's instructions are not part of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DefinitionDigest([u8; 32]);

impl DefinitionDigest {
    /// The digest of a routine with this task and trigger.
    pub fn of(task: &Value, trigger: &ActionTrigger) -> Result<Self> {
        let definition = json!({
            "task": canonicalize_json(&without_check(task)),
            "trigger": canonicalize_json(&serde_json::to_value(trigger)?),
        });
        Ok(Self(
            Sha256::digest(serde_json::to_vec(&definition)?).into(),
        ))
    }
}

/// As it is stored.
impl std::fmt::Display for DefinitionDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&hex::encode(self.0))
    }
}

impl std::fmt::Debug for DefinitionDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// That a run is a trial, as its record keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRun {
    /// The owner started it themselves. A program may start one, but it
    /// doesn't let the routine be switched on.
    pub by_person: bool,
    /// What it tries out.
    pub definition: DefinitionDigest,
}

/// A trial about to start.
pub struct NewDryRun {
    /// See [`DryRun::by_person`].
    pub by_person: bool,
    /// The event it runs on, for a routine that waits for one.
    pub event: Option<AuthorizedEventRun>,
}

/// A versioned preview, independent of the action's legacy activation trial.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrialRequest {
    #[schema(value_type = i64, minimum = 1)]
    pub expected_revision: crate::event_runs::ConfigurationRevision,
    #[schema(value_type = String, format = Uuid)]
    pub idempotency_key: Uuid,
}

/// A new claim already has its run log entry. A replay must not run or release it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialAdmission {
    Started(crate::event_runs::ClaimToken),
    Replay(Uuid),
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrialMode {
    DryRun,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrialReceipt {
    #[schema(value_type = String, format = Uuid)]
    pub run_id: Uuid,
    pub revision: i64,
    pub mode: TrialMode,
}

/// The run's own state, not whichever trial happens to be newest.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrialView {
    #[serde(flatten)]
    pub receipt: TrialReceipt,
    pub status: RunStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    /// The execution window and claim elapsed without a recorded outcome.
    /// This is a read-time hint. The run log remains authoritative.
    pub claim_expired: bool,
    pub drafts: Vec<TrialDraft>,
}

impl TrialView {
    pub(crate) fn check_claim(&mut self, expires: Option<DateTime<Utc>>, now: DateTime<Utc>) {
        self.claim_expired = self.status == RunStatus::Running
            && self.finished_at.is_none()
            && self.started_at + crate::models::MAX_ACTION_TIME < now
            && expires.is_none_or(|deadline| deadline < now);
    }
}

/// The board shows one line per action. Its projection never contains the
/// structured payload or a list of recipients.
#[derive(Debug, Serialize, ToSchema)]
pub struct TrialDraft {
    pub summary: String,
}

impl From<DraftedAction> for TrialDraft {
    fn from(draft: DraftedAction) -> Self {
        // The original summary can itself name a recipient. For addressed
        // actions expose only their kind, even for a new summary format.
        let summary = if draft.recipients.is_empty() {
            draft.summary
        } else {
            draft.action_type.unwrap_or_else(|| "action".into())
        };
        Self { summary }
    }
}

/// Something a trial would have done outside Rox.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DraftedAction {
    /// The type of action, e.g. `send_email`; absent for one no type names,
    /// which the routine will ask about each time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub action_type: Option<String>,
    /// What it would do, in one line.
    pub summary: String,
    /// What else to say of it, for a client that words it itself.
    #[serde(default)]
    pub details: DraftDetails,
    /// Whom it would reach.
    pub recipients: Vec<String>,
    /// Exactly what it would have sent; absent when that is too large to keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Object, nullable = false)]
    pub content: Option<Value>,
}

/// What a drafted action's summary says beside its type and recipients.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DraftDetails {
    /// What it does when that is narrower than its type, e.g. `open_page`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub special: Option<String>,
    /// The connected app's tool it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub tool: Option<String>,
    /// What it is about, such as an email's subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub subject: Option<String>,
}

/// A routine's latest trial, for its owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DryRunView {
    /// The run, which is also its agent session's id.
    #[schema(value_type = String, format = Uuid)]
    pub run_id: Uuid,
    /// Where it is, or how it ended.
    pub status: RunStatus,
    /// Whether the owner started it themselves.
    pub by_person: bool,
    /// Whether it tried out what the routine does now. An older one doesn't
    /// let it be switched on.
    pub current: bool,
    pub started_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub finished_at: Option<DateTime<Utc>>,
    /// What it would have done outside Rox, in order.
    pub drafts: Vec<DraftedAction>,
}

/// A trial on record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDryRun {
    pub run_id: Uuid,
    pub status: RunStatus,
    pub by_person: bool,
    /// The digest it was stored with ([`DefinitionDigest`]).
    pub definition: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Finds trials on record. Object-safe: the service holds it erased.
#[async_trait::async_trait]
pub trait DryRunRecords: Send + Sync + 'static {
    /// `routine`'s latest trial.
    async fn latest(&self, routine: Uuid) -> Result<Option<StoredDryRun>>;

    /// `routine`'s latest trial of `definition` that its owner started and
    /// that ran to the end.
    async fn tried_out(&self, routine: Uuid, definition: DefinitionDigest) -> Result<Option<Uuid>>;
}

/// What a routine may do without asking, kept with its bot. Object-safe, as
/// above.
#[async_trait::async_trait]
pub trait RoutinePermissions: Send + Sync + 'static {
    /// What trial `run` drafted, in order.
    async fn drafts(&self, run: Uuid) -> Result<Vec<DraftedAction>>;

    /// Let `routine` do what trial `run` drafted, to whom it drafted it, in
    /// place of all it was allowed before. Without a trial it is allowed
    /// nothing. Only for the owner in person.
    async fn allow(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: Uuid,
        run: Option<Uuid>,
    ) -> Result<()>;

    /// Also let `routine` do what trial `run` drafted, to whom it drafted it,
    /// besides all it is allowed. Only for the owner in person.
    async fn allow_also(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: Uuid,
        run: Uuid,
    ) -> Result<()>;

    /// End everything `routine` is allowed.
    async fn end(&self, owner: &RoxUserIdStr<'static>, bot: BotId, routine: Uuid) -> Result<()>;
}

/// Finds an event for a trial of a routine that waits for one. Object-safe,
/// as above.
#[async_trait::async_trait]
pub trait DryRunEvents: Send + Sync + 'static {
    /// The last event `routine` would run on that its owner may still read.
    async fn last_matching(&self, routine: &ScheduledAction) -> Result<Option<AuthorizedEventRun>>;
}

/// The events Rox still has on record for an owner: those any of their
/// routines were given.
pub trait RecentEvents: Send + Sync + 'static {
    /// The latest of them, newest first.
    fn recent_events(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<EventReference>, rootcause::Report>> + Send;
}

/// [`DryRunEvents`] over the events on record, each read as the owner.
pub struct RecordedEvents<Events, Access> {
    pub events: Arc<Events>,
    pub access: Arc<Access>,
}

#[async_trait::async_trait]
impl<Events: RecentEvents, Access: CurrentOwnerAccess> DryRunEvents
    for RecordedEvents<Events, Access>
{
    async fn last_matching(&self, routine: &ScheduledAction) -> Result<Option<AuthorizedEventRun>> {
        let (Some(filters), Some(action_id)) = (routine.trigger.event_filters(), routine.id) else {
            return Ok(None);
        };
        let owner = routine.owner_user()?;
        let recent = self
            .events
            .recent_events(owner)
            .await
            .map_err(|error| anyhow::anyhow!("could not read recent events: {error}"))?;
        // An event from before the routine was made still shows what it does.
        let configuration = EventActionConfiguration {
            action_id,
            owner: routine.owner.clone(),
            enabled: true,
            revision: routine.configuration_revision,
            filters: filters.clone(),
            activated_at: DateTime::<Utc>::MIN_UTC,
            parent_id: routine.parent_id(),
            bot: None,
        };

        for event in recent {
            if !configuration
                .filters
                .matches(&event, configuration.activated_at)
            {
                continue;
            }
            let access = self
                .access
                .authorize(owner, &event)
                .await
                .map_err(|error| anyhow::anyhow!("could not check an event's access: {error}"))?;
            let pending = PendingEventRun {
                action_id,
                revision: configuration.revision,
                event,
                retried_since: Utc::now(),
                condition_met: false,
                traceparent: None,
            };
            if let Some(access) = access
                && let Ok(run) = AuthorizedEventRun::prepare(pending, &configuration, access)
            {
                return Ok(Some(run));
            }
        }
        Ok(None)
    }
}

/// What a routine's service needs to try routines out.
#[derive(Clone)]
pub struct DryRuns {
    pub records: Arc<dyn DryRunRecords>,
    pub permissions: Arc<dyn RoutinePermissions>,
    pub events: Arc<dyn DryRunEvents>,
}
