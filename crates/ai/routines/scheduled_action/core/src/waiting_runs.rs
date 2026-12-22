//! Bots' runs that wait for their owner's approval.
//!
//! An agent that asks its owner something ends its turn. Its run then holds
//! nothing but its routine's slot: no process, model or clock works for it.
//! When the owner answers, one instance takes the run up again and tells the
//! same agent session the answer; when nobody answers in a day, the run ends as
//! expired, which is no failure.

use anyhow::Result;
use bot_id::BotId;
use chrono::{DateTime, Duration, Utc};
use routine_program::StepRecord;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::event_runs::{ConfigurationRevision, EventRunKey, FinalizationResult, FinalizeEventRun};
use super::execution::ExecutionHandle;
use super::models::{RunInfo, ScheduledAction};
use super::sponsorship::{SponsorshipBindingToken, SponsorshipGrant};

/// How long a wait that is over keeps its routine's slot, so the run is closed
/// for what it is before another one starts.
pub const CLOSING_TIME: Duration = Duration::minutes(10);

/// Most waiting runs one pass takes up.
pub const RUNS_PER_PASS: u16 = 20;

/// What a run asked its owner, and where that stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedAction {
    /// What it wanted to do, in one line.
    pub summary: String,
    pub answer: OwnerAnswer,
    /// When it stops being answerable.
    pub expires_at: DateTime<Utc>,
}

/// The owner's answer to what a run asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerAnswer {
    /// None yet, and they still can.
    Waiting,
    /// They allowed it. The agent has to ask for exactly it again.
    Approved,
    Declined,
    /// Nobody answered in time.
    Expired,
    /// They were asked to use the agent's browser themselves, and haven't
    /// finished.
    AtBrowser,
    /// They did that and gave the browser back.
    Done,
    /// They didn't come to the browser in time.
    NeverCame,
}

impl OwnerAnswer {
    /// Whether it is the owner's word on what was asked, for the agent to go
    /// on with.
    pub fn is_given(self) -> bool {
        matches!(self, Self::Approved | Self::Declined | Self::Done)
    }

    /// Whether its time ran out.
    fn is_too_late(self) -> bool {
        matches!(self, Self::Expired | Self::NeverCame)
    }
}

/// What runs asked their owners. Object-safe: runners hold it erased.
#[async_trait::async_trait]
pub trait OwnerAnswers: Send + Sync + 'static {
    /// What `run` asked that is still open, and what was answered or ran out
    /// since `since`. An approval already used isn't among them.
    async fn of_run(&self, run: Uuid, since: DateTime<Utc>) -> Result<Vec<AskedAction>>;

    /// [`RoutineEdited`] in the language `owner` reads.
    async fn routine_edited(&self, owner: &RoxUserIdStr<'static>) -> Result<RoutineEdited>;
}

/// Why a run ends with its agent: its routine was edited while it waited, so
/// the steps left are no longer the ones it began. No failure of its work.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct RoutineEdited(pub String);

/// The error a runner ends a run's turn with when the run waits for its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the run waits for its owner")]
pub struct WaitsForOwner {
    /// When the last thing it asked stops being answerable.
    pub until: DateTime<Utc>,
    /// Whether it waits only for help in its browser, which its owner was told
    /// about when the agent asked.
    pub owner_told: bool,
}

impl WaitsForOwner {
    /// The wait for something to approve.
    pub fn until(until: DateTime<Utc>) -> Self {
        Self {
            until,
            owner_told: false,
        }
    }

    /// The wait for `asked`, if there is anything in it to wait for or tell.
    pub fn of(asked: &[AskedAction]) -> Option<Self> {
        let open = || asked.iter().filter(|asked| !asked.answer.is_too_late());
        let until = open().map(|asked| asked.expires_at).max()?;
        let owner_told =
            open().all(|asked| matches!(asked.answer, OwnerAnswer::AtBrowser | OwnerAnswer::Done));
        Some(Self { until, owner_told })
    }
}

/// What a run did before it waited, kept for it to go on with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunSoFar {
    /// What started it, for its history once it ends.
    pub info: Option<RunInfo>,
    /// What the steps before its agent did, in order.
    pub steps: Vec<StepRecord>,
    /// What its code reads about the run, when code follows its agent.
    pub code_context: Option<Value>,
    /// The sponsorship that pays for it. It goes on under the same one or not
    /// at all.
    #[serde(default)]
    pub sponsorship: Option<SponsorshipGrant>,
    /// Set for a trial, which it stays to its end.
    #[serde(default)]
    pub trial: Option<WaitingTrial>,
    /// The routine's configuration its steps are from. A run kept without one
    /// counts as an edited routine's.
    #[serde(default)]
    pub configuration_revision: Option<ConfigurationRevision>,
}

/// What a trial that waits is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingTrial {
    /// See [`crate::dry_run::DryRun::by_person`].
    pub by_person: bool,
    /// Its agent made up the event it runs on.
    pub sample_event: bool,
}

/// A run about to wait.
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingRun {
    pub run_id: Uuid,
    pub action_id: Uuid,
    pub until: DateTime<Utc>,
    pub so_far: RunSoFar,
}

/// A waiting run this instance took up. No other one has it.
#[derive(Debug, Clone)]
pub struct TakenRun {
    pub run_id: Uuid,
    /// The agent whose session it is, which a routine that belongs to no bot
    /// doesn't say.
    pub agent: Option<BotId>,
    pub action: ScheduledAction,
    /// When it first started.
    pub started_at: DateTime<Utc>,
    /// When its last turn started: answers since then are news to its agent.
    pub turn_started_at: DateTime<Utc>,
    /// The event it runs for.
    pub event: Option<EventRunKey>,
    pub so_far: RunSoFar,
    /// Its owner asked it to stop meanwhile.
    pub stop_requested: bool,
}

/// Keeps waiting runs. Object-safe, as above.
#[async_trait::async_trait]
pub trait WaitingRuns: Send + Sync + 'static {
    /// Make a run in progress wait, keeping its routine's slot until the wait
    /// is over and [`CLOSING_TIME`] more. Fails when the run no longer holds
    /// that slot.
    async fn wait(&self, run: WaitingRun) -> Result<()>;

    /// Runs whose wait is over: an answer came, the time ran out, or the
    /// owner stopped the run or paused its bot.
    async fn due(&self, now: DateTime<Utc>, limit: u16) -> Result<Vec<Uuid>>;

    /// Take up waiting run `run`, with the time a new run gets from `now`.
    /// `None` when another instance has.
    async fn take(&self, run: Uuid, now: DateTime<Utc>) -> Result<Option<TakenRun>>;

    /// Finish the event a taken run ran for, with its history and its
    /// routine's slot, as the event's own dispatch would have.
    async fn finalize_event(&self, run: FinalizeEventRun) -> Result<FinalizationResult>;
}

/// Goes on with a run's agent session where it left off.
pub trait RunContinuations: Send + Sync + 'static {
    /// Tell the session `text` as its next prompt and wait for the turn it
    /// starts to end, as a run's first turn is waited for.
    fn go_on(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        text: String,
    ) -> impl Future<Output = Result<()>> + Send;
}

/// Sends a session its next prompt. Object-safe, as above.
#[async_trait::async_trait]
pub trait SessionReplies: Send + Sync + 'static {
    /// Send `text` once to the session `to` names, as the prompt with its
    /// action id. Never send it again after a failure: it may have arrived.
    /// `binding` is the payer's of a sponsored turn, which starts now with it
    /// or is refused: a queued prompt would lose it.
    async fn reply(
        &self,
        to: agent_session_core::routines::RoutineSessionAction,
        text: String,
        binding: Option<SponsorshipBindingToken>,
    ) -> Result<()>;
}

/// What an agent is told about the answers to what it asked.
pub(crate) fn answers_prompt(asked: &[AskedAction]) -> String {
    let mut prompt = "The owner answered what you asked during this routine:".to_owned();
    for asked in asked {
        let outcome = match asked.answer {
            OwnerAnswer::Approved => {
                "approved. It is not done yet: make exactly the same call again to do it"
            }
            OwnerAnswer::Declined => "declined. Do not do it another way",
            OwnerAnswer::Expired => "not answered in time, so it is not done",
            OwnerAnswer::Waiting => {
                "not answered yet. Do not ask again; you will be told when it is"
            }
            OwnerAnswer::AtBrowser => {
                "not done yet. Do not use the browser or ask again; you will be told when it is"
            }
            OwnerAnswer::Done => {
                "done, and the browser is yours again. Read the page anew before you go on"
            }
            OwnerAnswer::NeverCame => "nobody came, so it is not done. Do not open that site",
        };
        prompt.push_str("\n- ");
        prompt.push_str(&asked.summary);
        prompt.push_str(": ");
        prompt.push_str(outcome);
        prompt.push('.');
    }
    prompt.push_str("\nFinish the routine's task with that.");
    prompt
}
