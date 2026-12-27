//! One firing, one run: what a run is keyed by, how it ends, and what it did
//! outside Rox.
//!
//! A run is recorded under what started it before it does anything, so the
//! same firing can't run twice. Each action outside Rox is recorded under that
//! key before it is taken: a repeat of a firing whose first attempt died after
//! one doesn't run its agent again, because the agent would take other steps
//! in another order and could act twice.

use agent_session_core::routines::RoutineSessionError;
use ai_admission::bot_limit::BotLimitReached;
use ai_billing_core::AiAdmissionError;
use anyhow::Result;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::dry_run::DryRun;
use super::event_trigger::EventId;
use super::models::RoutineAppsError;
use super::ports::RoutineRun;
use super::sponsorship::{SponsorshipDenied, SponsorshipPauseReason};
use super::waiting_runs::RoutineEdited;

#[cfg(test)]
mod test;

/// Failed runs in a row that stop a bot's routine.
pub const FAILURES_BEFORE_STOP: i32 = 3;

/// How long a run waits to be tried again when its owner's runs in progress may
/// still spend what is left of their daily limit.
pub const POSTPONED_FOR: Duration = Duration::minutes(2);

/// Events a bot's routine holds while it is busy; its next run takes them all.
pub const MAX_QUEUED_EVENTS: u16 = 20;

/// What started a run. A routine has one run per key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKey {
    /// The time its schedule planned.
    Planned(DateTime<Utc>),
    /// The event it watches.
    Event(EventId),
    /// Its owner, by hand: every start is a run of its own.
    Manual(Uuid),
    /// Its owner, by confirming a plan of it: one run per confirmation.
    Confirmed(Uuid),
}

impl RunKey {
    /// The key of the run `firing` starts under the id `run_id`.
    pub fn of(firing: &RoutineRun<'_>, run_id: Uuid) -> Self {
        match firing {
            RoutineRun::Scheduled { scheduled_for } => Self::Planned(*scheduled_for),
            RoutineRun::Event(run) => Self::Event(run.pending.event.event_id()),
            RoutineRun::Manual { .. } => Self::Manual(run_id),
        }
    }

    /// Whether a run under this key whose process died before it acted outside
    /// Rox may be started again. Not a confirmed plan's: its code may have
    /// changed things in Rox, and its owner can look and confirm again.
    pub fn may_restart(self) -> bool {
        !matches!(self, Self::Confirmed(_))
    }
}

impl std::fmt::Display for RunKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // As precise as the stored firing time.
            Self::Planned(at) => {
                write!(f, "at:{}", at.to_rfc3339_opts(SecondsFormat::Micros, true))
            }
            Self::Event(event) => write!(f, "event:{}", event.as_uuid()),
            Self::Manual(run) => write!(f, "manual:{run}"),
            Self::Confirmed(confirmation) => write!(f, "plan:{confirmation}"),
        }
    }
}

/// Where a run is, or how it ended.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum RunStatus {
    Running,
    /// It asked its owner something and holds until they answer.
    WaitingForOwner,
    Completed,
    /// Its work failed. Only this counts toward [`FAILURES_BEFORE_STOP`].
    Failed,
    /// Its time came while another run was in progress.
    Skipped,
    /// An approval it needed ran out.
    Expired,
    /// A spending limit or cap stopped it.
    LimitReached,
    /// Its owner or a shutdown stopped it, or it was refused before it began.
    Cancelled,
}

impl RunStatus {
    /// The status as it is stored.
    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// How a run with this `result` ended, when no one stopped it.
    pub(crate) fn of(result: &Result<()>) -> Self {
        let Err(error) = result else {
            return Self::Completed;
        };
        if let Some(halt) = error.downcast_ref::<RunHalted>() {
            return match halt {
                RunHalted::ApprovalExpired | RunHalted::NeedsLogin => Self::Expired,
                RunHalted::SpendCapReached => Self::LimitReached,
                RunHalted::BotPaused => Self::Cancelled,
            };
        }
        if error.is::<BotLimitReached>() {
            return Self::LimitReached;
        }
        if error.is::<RoutineEdited>() {
            return Self::Cancelled;
        }
        // It waits for its owner to connect the app, however often it comes up.
        if matches!(
            error.downcast_ref(),
            Some(RoutineAppsError::NotConnected(_))
        ) {
            return Self::Cancelled;
        }
        // A refusal of the agent's prompt keeps the session's own error type.
        let refusal = match error.downcast_ref::<RoutineSessionError>() {
            Some(RoutineSessionError::Admission(refusal)) => Some(refusal),
            _ => error.downcast_ref::<AiAdmissionError>(),
        };
        match refusal {
            Some(AiAdmissionError::Denied(_)) => return Self::LimitReached,
            // Its owner is asked for the consent, as for one denied below.
            Some(
                AiAdmissionError::RoutineConsent
                | AiAdmissionError::ProcessingPinned
                | AiAdmissionError::Unavailable,
            ) => {
                return Self::Cancelled;
            }
            None => {}
        }
        if let Some(denied) = error.downcast_ref::<SponsorshipDenied>() {
            return match denied.reason {
                SponsorshipPauseReason::ConsentExpired => Self::Expired,
                SponsorshipPauseReason::CeilingReached => Self::LimitReached,
                _ => Self::Cancelled,
            };
        }
        Self::Failed
    }
}

/// A run that ended early for a reason that isn't a failure of its work. A
/// runner returns it as the run's error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RunHalted {
    #[error("An approval this run asked for wasn't given in time.")]
    ApprovalExpired,
    /// Nobody came to the browser its bot asked for help in.
    #[error("Sign-in needed: nobody signed in to the website this run's bot was on in time.")]
    NeedsLogin,
    #[error("This run reached its spending cap.")]
    SpendCapReached,
    #[error("This run stopped because its bot was paused.")]
    BotPaused,
}

/// Something a run did outside Rox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ExternalAction {
    /// The type of action, e.g. `send_email`.
    pub kind: String,
    /// What it did, for the owner.
    pub summary: String,
}

/// A repeat of a firing whose first attempt had already acted outside Rox.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", already_acted(.0))]
pub struct AlreadyActed(pub Vec<ExternalAction>);

fn already_acted(actions: &[ExternalAction]) -> String {
    let done: Vec<&str> = actions
        .iter()
        .map(|action| action.summary.as_str())
        .collect();
    format!(
        "This run was cut short after it had acted, so it wasn't repeated. Already done: {}.",
        done.join("; ")
    )
}

/// A run about to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewRun {
    pub action_id: Uuid,
    pub key: RunKey,
    /// Its claim's token.
    pub run_id: Uuid,
    pub started_at: DateTime<Utc>,
    /// Set when it is a trial.
    pub dry_run: Option<DryRun>,
}

/// Whether a run may start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeginRun {
    /// Nothing ran under its key, or an attempt that died before it acted.
    Started,
    /// The attempt that died under its key had taken these actions.
    ActedBefore(Vec<ExternalAction>),
    /// A run under its key ended, or began and may not start again: this
    /// firing is done.
    AlreadyRan,
}

/// Why an action couldn't be recorded. Don't take the action then.
#[derive(Debug, thiserror::Error)]
pub enum RecordActionError {
    /// The id isn't a run's in progress: a conversation, or a run that ended.
    #[error("no run in progress has this id")]
    NotRunning,
    #[error("the action couldn't be recorded: {0}")]
    Store(#[from] anyhow::Error),
}

/// Records runs and what they do. Object-safe, so whatever acts for a run can
/// hold it without knowing the store.
#[async_trait::async_trait]
pub trait RunLog: Send + Sync + 'static {
    /// Record `run` as running, under the claim its caller holds. The claim
    /// means no other attempt is alive, so one still open under its key is
    /// taken over ([`RunKey::may_restart`]; else it counts as having run), and
    /// one open under another key is closed as cancelled.
    async fn begin(&self, run: NewRun) -> Result<BeginRun>;

    /// Take back run `run_id`, which began and did nothing: forget it, give its
    /// routine's claim back, and make the events it took pending again. Its
    /// firing or events are due as before, but not started before `until`, so
    /// routines that wait can't keep others from their turn. The events aren't
    /// weighed again, and what can't be checked about any event of the routine
    /// is retried from `until` on. Fails, changing nothing, when the run no
    /// longer holds its claim.
    async fn postpone(&self, run_id: Uuid, until: DateTime<Utc>) -> Result<()>;

    /// Close run `run_id` as `status`. A failure adds to its bot's routine's
    /// count and stops the routine at [`FAILURES_BEFORE_STOP`]; a completed
    /// run restarts it. A bot's routine's firings that came due meanwhile are
    /// recorded as skipped. Whether this run stopped the routine; closing a
    /// run again changes nothing.
    ///
    /// A trial counts neither way. One its owner started that completed lifts
    /// [`crate::block_reasons::BlockReason::AwaitingDryRun`], if the routine
    /// still does what was tried out.
    async fn finish(&self, run_id: Uuid, status: RunStatus, at: DateTime<Utc>) -> Result<bool>;

    /// Say whether run `run_id` waits for its owner's answer. Nothing happens
    /// when it isn't in progress.
    async fn set_waiting(&self, run_id: Uuid, waiting: bool) -> Result<()>;

    /// Whether `run_id` is a trial in progress, whose actions are only drafted.
    async fn is_dry_run(&self, run_id: Uuid) -> Result<bool>;

    /// Whether the bot of the routine `run_id` runs is paused.
    async fn is_bot_paused(&self, run_id: Uuid) -> Result<bool>;

    /// Record that run `run_id` is about to act outside Rox: `kind` is the
    /// type of action and `summary` says what it does, for its owner. Call it
    /// before the outside call, and don't make the call when this fails. An
    /// agent step's run id is its session's id.
    async fn record_external_action(
        &self,
        run_id: Uuid,
        kind: &str,
        summary: &str,
    ) -> Result<(), RecordActionError>;
}

/// A host that keeps no record of runs: every run starts.
pub struct NoRunLog;

#[async_trait::async_trait]
impl RunLog for NoRunLog {
    async fn begin(&self, _run: NewRun) -> Result<BeginRun> {
        Ok(BeginRun::Started)
    }

    async fn postpone(&self, _run_id: Uuid, _until: DateTime<Utc>) -> Result<()> {
        anyhow::bail!("no run on record to put off")
    }

    async fn finish(&self, _run_id: Uuid, _status: RunStatus, _at: DateTime<Utc>) -> Result<bool> {
        Ok(false)
    }

    async fn set_waiting(&self, _run_id: Uuid, _waiting: bool) -> Result<()> {
        Ok(())
    }

    async fn is_dry_run(&self, _run_id: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn is_bot_paused(&self, _run_id: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn record_external_action(
        &self,
        _run_id: Uuid,
        _kind: &str,
        _summary: &str,
    ) -> Result<(), RecordActionError> {
        Err(RecordActionError::NotRunning)
    }
}
