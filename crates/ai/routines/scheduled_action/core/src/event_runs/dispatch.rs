//! Current-owner preparation, one fenced start, and terminal bookkeeping.

use std::sync::Arc;

use futures::FutureExt;

use super::condition::{ConditionError, ConditionVerdict, EventConditionCheck, NoConditionCheck};
use super::*;
use crate::event_rollout::EventRoutineRollout;
use crate::event_trigger::{ConditionRequirement, EventName};
use crate::models::{ConditionResult, MAX_ACTION_TIME};
use crate::run_lifecycle::MAX_QUEUED_EVENTS;
use crate::sponsorship::{DisabledSponsorshipGate, ScheduledSponsorshipGate, SponsorshipDenied};

/// How long after admission, or after its routine was put off, a condition that
/// cannot be checked is retried before the run is skipped as unavailable.
pub const CONDITION_RETRY_WINDOW: chrono::Duration = chrono::Duration::minutes(10);

#[cfg(test)]
mod test;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchResult {
    Cancelled(CancellationReason),
    /// Another worker won, the action is busy, configuration changed, or the
    /// run was put off.
    NotStarted,
    /// The run waits for its owner; whoever takes it up again finalizes it.
    Waiting,
    Finished(FinalizationResult),
}

/// Worker-facing use cases; transport scheduling does not decide eligibility.
pub trait EventRunDispatch: Send + Sync + 'static {
    fn pending(
        &self,
        limit: PageSize,
    ) -> impl Future<Output = Result<Vec<PendingEventRun>, Report>> + Send;
    fn reconcile(&self, limit: PageSize) -> impl Future<Output = Result<u16, Report>> + Send;
    /// Errors before claim leave work pending. Errors after claim leave it
    /// started for deadline reconciliation, never available for execution again.
    fn dispatch(
        &self,
        pending: PendingEventRun,
        cancellation: impl Future<Output = ()> + Send,
    ) -> impl Future<Output = Result<DispatchResult, Report>> + Send;
}

pub struct EventDispatchService<R, A, E, O, C = NoConditionCheck> {
    repository: Arc<R>,
    access: Arc<A>,
    executor: Arc<E>,
    rollout: O,
    conditions: Arc<C>,
    sponsorship: Arc<dyn ScheduledSponsorshipGate>,
}

impl<R, A, E, O> EventDispatchService<R, A, E, O> {
    /// Without [`Self::with_conditions`], conditional runs are skipped as unavailable.
    /// Runs only for owners `rollout` enables; the rest are cancelled.
    pub fn new(repository: Arc<R>, access: Arc<A>, executor: Arc<E>, rollout: O) -> Self {
        Self {
            repository,
            access,
            executor,
            rollout,
            conditions: Arc::new(NoConditionCheck),
            sponsorship: Arc::new(DisabledSponsorshipGate),
        }
    }
}

impl<R, A, E, O, C> EventDispatchService<R, A, E, O, C> {
    pub fn with_conditions<D>(self, conditions: Arc<D>) -> EventDispatchService<R, A, E, O, D> {
        EventDispatchService {
            repository: self.repository,
            access: self.access,
            executor: self.executor,
            rollout: self.rollout,
            conditions,
            sponsorship: self.sponsorship,
        }
    }

    pub fn with_sponsorship(mut self, sponsorship: Arc<dyn ScheduledSponsorshipGate>) -> Self {
        self.sponsorship = sponsorship;
        self
    }
}

impl<R: EventRunRepository, A, E, O, C> EventDispatchService<R, A, E, O, C> {
    async fn cancel(
        &self,
        pending: &PendingEventRun,
        reason: CancellationReason,
    ) -> Result<DispatchResult, Report> {
        self.repository
            .cancel_pending(pending.key(), pending.revision, reason)
            .await?;
        Ok(DispatchResult::Cancelled(reason))
    }

    /// Skip `pending`, its history recorded under `run`, the id its
    /// condition check's AI was recorded under.
    async fn skip(
        &self,
        pending: &PendingEventRun,
        condition: ConditionResult,
        run: ClaimToken,
    ) -> Result<DispatchResult, Report> {
        let reason = match condition {
            ConditionResult::NotMet { .. } => CancellationReason::ConditionNotMet,
            ConditionResult::Unavailable => CancellationReason::ConditionUnavailable,
        };
        let record = ActionExecutionRecord {
            id: Some(run.as_uuid()),
            ..ActionExecutionRecord::skipped(pending.action_id, Utc::now(), condition)
        };
        self.repository
            .skip_pending(pending.key(), pending.revision, reason, record)
            .await?;
        Ok(DispatchResult::Cancelled(reason))
    }
}

impl<
    R: EventRunRepository,
    A: CurrentOwnerAccess,
    E: EventExecutor,
    O: EventRoutineRollout,
    C: EventConditionCheck,
> EventRunDispatch for EventDispatchService<R, A, E, O, C>
{
    async fn pending(&self, limit: PageSize) -> Result<Vec<PendingEventRun>, Report> {
        self.repository.pending_runs(limit).await
    }

    async fn reconcile(&self, limit: PageSize) -> Result<u16, Report> {
        self.repository.reconcile(Utc::now(), limit).await
    }

    async fn dispatch(
        &self,
        pending: PendingEventRun,
        cancellation: impl Future<Output = ()> + Send,
    ) -> Result<DispatchResult, Report> {
        let Some(configuration) = self
            .repository
            .current_configuration(pending.action_id)
            .await?
        else {
            return self.cancel(&pending, CancellationReason::Superseded).await;
        };
        let authorized = match self.authorize(&pending, &configuration).await? {
            Eligible::Yes(authorized) => authorized,
            Eligible::Ended(result) => return Ok(result),
        };
        if let Err(error) = self
            .sponsorship
            .authorize_queued_action_id(pending.action_id)
            .await
        {
            if error.is::<SponsorshipDenied>() {
                return self.cancel(&pending, CancellationReason::NotEnabled).await;
            }
            return Err(
                rootcause::Report::new(std::io::Error::other(error.to_string())).into_dynamic(),
            );
        }
        // The run's id from here on: its condition check's AI, its history
        // when skipped, and its claim all carry it.
        let token = ClaimToken::generate();
        let authorized = match self.weigh(authorized, &configuration, token).await? {
            Eligible::Yes(authorized) => authorized.run,
            Eligible::Ended(result) => return Ok(result),
        };
        let queued = if configuration.bot.is_some() {
            self.queued_with(&pending, &configuration).await?
        } else {
            Vec::new()
        };
        let mut cancellation = std::pin::pin!(cancellation);
        // Authorization may have been in flight when intake stopped. Do not
        // start a fresh claim after shutdown; already-started claims are terminal.
        if cancellation.as_mut().now_or_never().is_some() {
            return Ok(DispatchResult::NotStarted);
        }
        let started_at = Utc::now();
        let Some(mut run) = self
            .repository
            .claim(authorized, token, started_at, started_at + MAX_ACTION_TIME)
            .await?
        else {
            return Ok(DispatchResult::NotStarted);
        };
        if !queued.is_empty() {
            run.joined = self.join(pending.action_id, token, queued).await;
        }
        // The committed claim is the linearization point. Do not reload config
        // or undo execution for a disable/update after this point.
        let execution = self.executor.execute(&run, cancellation).await;
        match execution.unfinished {
            Some(Unfinished::WaitsForOwner) => return Ok(DispatchResult::Waiting),
            Some(Unfinished::Postponed) => return Ok(DispatchResult::NotStarted),
            None => {}
        }
        let finalized = self
            .repository
            .finalize(FinalizeEventRun {
                key: run.run.pending.key(),
                token: run.token,
                finished_at: Utc::now(),
                execution,
            })
            .await?;
        Ok(DispatchResult::Finished(finalized))
    }
}

/// A pending run its owner may still have, with the event as the filters that
/// take part see it.
struct EligibleRun {
    run: AuthorizedEventRun,
    event: EventReference,
}

/// Whether a pending run goes on.
enum Eligible {
    Yes(Box<EligibleRun>),
    /// It was cancelled or skipped.
    Ended(DispatchResult),
}

impl<
    R: EventRunRepository,
    A: CurrentOwnerAccess,
    E: EventExecutor,
    O: EventRoutineRollout,
    C: EventConditionCheck,
> EventDispatchService<R, A, E, O, C>
{
    /// The other events waiting for `head`'s routine that its owner may still
    /// have and whose conditions hold, oldest first. The rest end here, as
    /// they would on their own turn; one that can't be checked now waits.
    async fn queued_with(
        &self,
        head: &PendingEventRun,
        configuration: &EventActionConfiguration,
    ) -> Result<Vec<EventReference>, Report> {
        let waiting = self
            .repository
            .queued_runs(head.action_id, MAX_QUEUED_EVENTS.try_into()?)
            .await?;
        let mut queued = Vec::new();

        for pending in waiting {
            if pending.key() == head.key() {
                continue;
            }
            let checked = async {
                match self.authorize(&pending, configuration).await? {
                    // Its condition's AI is recorded under an id of its own,
                    // which its history takes when it is skipped.
                    Eligible::Yes(run) => {
                        self.weigh(run, configuration, ClaimToken::generate()).await
                    }
                    ended => Ok(ended),
                }
            };
            match checked.await {
                Ok(Eligible::Yes(run)) => queued.push(run.run.pending.event),
                Ok(Eligible::Ended(_)) => {}
                Err(_) => tracing::warn!(
                    action_id = %pending.action_id,
                    outcome = "queued_event_unchecked",
                    "leaving a queued event for a later run"
                ),
            }
        }
        Ok(queued)
    }

    /// Hand `queued` to the run under claim `token`. A failure leaves them for
    /// the next run: this one goes on with the event it claimed.
    async fn join(
        &self,
        action_id: Uuid,
        token: ClaimToken,
        queued: Vec<EventReference>,
    ) -> Vec<EventReference> {
        let events: Vec<EventId> = queued.iter().map(EventReference::event_id).collect();
        match self.repository.join_queued(action_id, token, &events).await {
            Ok(joined) => queued
                .into_iter()
                .filter(|event| joined.contains(&event.event_id()))
                .collect(),
            Err(_) => {
                tracing::warn!(%action_id, "could not hand queued events to a run");
                Vec::new()
            }
        }
    }

    /// Whether `pending`'s owner still wants and may have its event.
    async fn authorize(
        &self,
        pending: &PendingEventRun,
        configuration: &EventActionConfiguration,
    ) -> Result<Eligible, Report> {
        if let Err(reason) = configuration.check_pending(pending) {
            return self.cancel(pending, reason).await.map(Eligible::Ended);
        }
        let Owner::User(owner) = &configuration.owner else {
            return self
                .cancel(pending, CancellationReason::NotUserOwned)
                .await
                .map(Eligible::Ended);
        };
        let rollout = async {
            let events = self.rollout.enabled_for(owner).await?;
            // A task date trigger needs its own rollout too; without it the
            // run is cancelled like one without event routines.
            let events = events
                && (!pending.event.event_name().is_task_date()
                    || self.rollout.task_dates_enabled_for(owner).await?);
            if !events || pending.event.labels_gained().is_empty() {
                return Ok((events, true));
            }
            Ok((true, self.rollout.email_labels_enabled_for(owner).await?))
        };
        let labels_enabled = match rollout.await {
            Ok((true, labels)) => labels,
            Ok((false, _)) => {
                return self
                    .cancel(pending, CancellationReason::NotEnabled)
                    .await
                    .map(Eligible::Ended);
            }
            // An unreadable flag leaves the run pending, like authorization
            // below, until the retry window closes.
            Err(error) if Utc::now() < pending.retried_since + CONDITION_RETRY_WINDOW => {
                return Err(error);
            }
            Err(error) => {
                tracing::warn!(
                    action_id = %pending.action_id,
                    ?error,
                    outcome = "rollout_unavailable",
                    "cancelling event run whose rollout flag could not be read"
                );
                return self
                    .cancel(pending, CancellationReason::NotEnabled)
                    .await
                    .map(Eligible::Ended);
            }
        };
        // Without their rollout, label filters take no part: a run only they
        // took is cancelled, and one a receipt filter took too is weighed as
        // plain received mail, under that filter's condition.
        let event = if labels_enabled {
            pending.event.clone()
        } else {
            pending.event.without_labels()
        };
        if !labels_enabled
            && (event.event_name() == EventName::EmailLabeled
                || !configuration
                    .filters
                    .matches(&event, configuration.activated_at))
        {
            return self
                .cancel(pending, CancellationReason::NotEnabled)
                .await
                .map(Eligible::Ended);
        }
        // Unavailability propagates without cancelling or claiming queued work.
        let Some(access) = self.access.authorize(owner, &pending.event).await? else {
            return self
                .cancel(pending, CancellationReason::AccessDenied)
                .await
                .map(Eligible::Ended);
        };
        match AuthorizedEventRun::prepare(pending.clone(), configuration, access) {
            Ok(run) => Ok(Eligible::Yes(Box::new(EligibleRun { run, event }))),
            Err(reason) => self.cancel(pending, reason).await.map(Eligible::Ended),
        }
    }

    /// Whether the conditions on `eligible`'s event hold, their AI recorded
    /// under the run id `token`.
    async fn weigh(
        &self,
        eligible: Box<EligibleRun>,
        configuration: &EventActionConfiguration,
        token: ClaimToken,
    ) -> Result<Eligible, Report> {
        let pending = &eligible.run.pending;
        // Weighed, and paid for, before its run was put off.
        if pending.condition_met {
            return Ok(Eligible::Yes(eligible));
        }
        let Owner::User(owner) = &configuration.owner else {
            return self
                .cancel(pending, CancellationReason::NotUserOwned)
                .await
                .map(Eligible::Ended);
        };
        if let ConditionRequirement::AnyOf(conditions) =
            configuration.filters.condition_requirement(&eligible.event)
        {
            match self
                .conditions
                .check(
                    owner,
                    &eligible.run,
                    &conditions,
                    configuration.condition_usage(owner.clone(), token),
                )
                .await
            {
                Ok(ConditionVerdict::Met(_)) => {}
                Ok(ConditionVerdict::NotMet(probability)) => {
                    let probability = probability.get();
                    return self
                        .skip(pending, ConditionResult::NotMet { probability }, token)
                        .await
                        .map(Eligible::Ended);
                }
                // Unavailability leaves the run pending for a later attempt
                // until the window closes, like authorization above.
                Err(ConditionError::Transient(error))
                    if Utc::now() < pending.retried_since + CONDITION_RETRY_WINDOW =>
                {
                    return Err(error);
                }
                Err(error) => {
                    tracing::warn!(
                        action_id = %pending.action_id,
                        error = ?error,
                        outcome = "condition_unavailable",
                        "skipping event run whose condition could not be checked"
                    );
                    return self
                        .skip(pending, ConditionResult::Unavailable, token)
                        .await
                        .map(Eligible::Ended);
                }
            }
        }
        Ok(Eligible::Yes(eligible))
    }
}
