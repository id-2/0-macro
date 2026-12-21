//! Trying bots' routines out, and what a routine that was tried out may do.

use super::*;
use crate::bot_limits::BotLimitKeeper;
use crate::dry_run::{DefinitionDigest, DryRunView, DryRuns, NewDryRun};

impl<Rpo: ScheduledActionRepo, Exe, Grants, Targets, Github, Code, Upgrades, Rollout, Plans>
    ScheduledActionServiceImpl<Rpo, Exe, Grants, Targets, Github, Code, Upgrades, Rollout, Plans>
{
    /// Let owners try their bots' routines out, and let a routine they then
    /// switch on do what its trial drafted. Without it a routine that is
    /// switched on asks about everything its bot asks about.
    pub fn with_dry_runs(mut self, dry_runs: DryRuns) -> Self {
        self.dry_runs = Some(dry_runs);
        self
    }

    /// Stop a bot's routine that is saved while its owner's daily limit for
    /// bots or its bot's cap is spent. Without it the next review of the limit
    /// does; no run starts past the limit either way.
    pub fn with_bot_limits(mut self, limits: Arc<BotLimitKeeper>) -> Self {
        self.limits = Some(limits);
        self
    }

    /// Give the just saved routine the reasons the limits have for it now.
    pub(super) async fn take_limit_reasons(&self, saved: &mut ScheduledAction) -> Result<()> {
        let (Some(limits), Some(_), Some(id)) = (&self.limits, &saved.bot, saved.id) else {
            return Ok(());
        };
        // Logged by its span. The routine is saved either way, and its runs
        // are held to the limit when they start.
        if limits.review(saved.owner_user()?).await.is_ok()
            && let Some(stored) = self.repo.get_action(&id).await?
        {
            saved.bot = stored.bot;
        }
        Ok(())
    }

    /// The owner is switching `action` on: let it do what its last trial of
    /// what it does now drafted, and nothing more.
    pub(super) async fn allow_what_was_tried(&self, action: &ScheduledAction) -> Result<()> {
        let (Some(dry_runs), Some(bot), Some(id)) = (&self.dry_runs, &action.bot, action.id) else {
            return Ok(());
        };
        let definition = DefinitionDigest::of(&action.task, &action.trigger)?;
        let trial = dry_runs.records.tried_out(id, definition).await?;
        dry_runs
            .permissions
            .allow(action.owner_user()?, bot.bot_id, id, trial)
            .await
    }

    /// What `action` does changed: end what it was allowed. It is off and has
    /// to be tried out again, and switching it on replaces what it may do, so
    /// a failure only leaves permissions nothing can use.
    pub(super) async fn end_permissions(&self, action: &ScheduledAction) {
        let (Some(dry_runs), Some(bot), Some(id), Ok(owner)) =
            (&self.dry_runs, &action.bot, action.id, action.owner_user())
        else {
            return;
        };
        if let Err(error) = dry_runs.permissions.end(owner, bot.bot_id, id).await {
            tracing::error!(?error, action_id = %id, "could not end a changed routine's permissions");
        }
    }

    pub(super) async fn try_out(
        &self,
        action: ScheduledAction,
        actor: Actor,
    ) -> Result<InProgressExecution>
    where
        Exe: ScheduledActionExecutor,
    {
        let (Some(dry_runs), Some(bot)) = (&self.dry_runs, &action.bot) else {
            return Err(ActionPolicyError::NotBotRoutine.into());
        };
        let others: Vec<BlockReason> = bot
            .block_reasons
            .iter()
            .copied()
            .filter(|reason| *reason != BlockReason::AwaitingDryRun)
            .collect();
        if !others.is_empty() {
            return Err(ActionPolicyError::Blocked(others).into());
        }

        // A schedule needs no event; a routine that has both runs as if its
        // time had come.
        let event = if action.trigger.has_schedule() {
            None
        } else {
            dry_runs.events.last_matching(&action).await?
        };
        let trial = NewDryRun {
            by_person: actor.is_person(),
            event,
        };
        self.executor.execute_dry_run(action, trial).await
    }

    pub(super) async fn last_trial(&self, action: &ScheduledAction) -> Result<Option<DryRunView>> {
        let (Some(dry_runs), Some(id)) = (&self.dry_runs, action.id) else {
            return Ok(None);
        };
        let Some(trial) = dry_runs.records.latest(id).await? else {
            return Ok(None);
        };
        let definition = DefinitionDigest::of(&action.task, &action.trigger)?;
        Ok(Some(DryRunView {
            run_id: trial.run_id,
            status: trial.status,
            by_person: trial.by_person,
            current: trial.definition == definition.to_string(),
            started_at: trial.started_at,
            finished_at: trial.finished_at,
            drafts: dry_runs.permissions.drafts(trial.run_id).await?,
        }))
    }
}
