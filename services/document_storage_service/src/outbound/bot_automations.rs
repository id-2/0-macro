//! The automations of a bot made from a template, as routines of that bot.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use anyhow::Context;
use bot_id::BotId;
use chrono::Utc;
use entity_kind::EntityAppearance;
use extensions::domain::{
    bot_template::{AutomationBlock, AutomationContent, InstalledTrigger, NewAutomation},
    models::PortError,
};
use model_owner::Owner;
use routine_program::{RoutineProgram, Step};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutine, BotRoutineRepo},
    event_runs::ConfigurationRevision,
    event_trigger::{ActionTrigger, EventFilter, EventFilters},
    models::{ActionKind, RunVisibility, Schedule, ScheduledAction},
    ports::ScheduledActionRepo,
};
use serde_json::{Value, json};
use uuid::Uuid;

/// The automations of a personal bot.
#[async_trait::async_trait]
pub trait BotAutomations: Send + Sync + 'static {
    /// Create or replace automations under their own ids, with their block
    /// reasons and switched off. Safe to repeat.
    async fn write(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        automations: &[NewAutomation],
    ) -> Result<(), PortError>;

    /// The bot's automations by id.
    async fn list(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<BTreeMap<Uuid, AutomationContent>, PortError>;
}

/// [`BotAutomations`] over the stored routines.
pub struct RoutineAutomations<Repo> {
    routines: Arc<Repo>,
    bots: Arc<dyn BotRoutineRepo>,
}

impl<Repo> RoutineAutomations<Repo> {
    /// Compose the routines with what keeps them from running.
    pub fn new(routines: Arc<Repo>, bots: Arc<dyn BotRoutineRepo>) -> Self {
        Self { routines, bots }
    }
}

/// An automation could not be read or written. The cause is in the logs.
#[derive(Debug, thiserror::Error)]
#[error("{0} failed")]
struct RoutinesFailed(&'static str);

fn failed(action: &'static str) -> impl Fn(anyhow::Error) -> PortError {
    move |error| {
        tracing::warn!(?error, action, "bot template step failed");
        PortError::new(RoutinesFailed(action))
    }
}

fn block_reasons(blocks: &BTreeSet<AutomationBlock>) -> Vec<BlockReason> {
    blocks
        .iter()
        .map(|block| match block {
            AutomationBlock::AwaitingDryRun => BlockReason::AwaitingDryRun,
            AutomationBlock::MissingConnection => BlockReason::MissingConnection,
        })
        .collect()
}

/// The task of a routine that only asks its bot, as the app saves one. It
/// names the apps it requires: once they are all connected, the harness service
/// lifts what holds it.
fn task(bot_id: BotId, automation: &NewAutomation) -> Value {
    let apps: Vec<Value> = automation
        .connections
        .iter()
        .map(|app| json!({ "app_slug": app, "server_name": app }))
        .collect();
    json!({
        "agent": { "bot_id": bot_id },
        "prompt": "",
        "user_prompt": automation.content.prompt,
        "mcp_servers": apps,
    })
}

fn trigger(installed: &InstalledTrigger) -> anyhow::Result<ActionTrigger> {
    Ok(match installed {
        InstalledTrigger::Schedule { cron, timezone } => ActionTrigger::Cron {
            schedule: Schedule::from_cron(cron.clone())?,
            timezone: *timezone,
        },
        // A template describes one filter.
        InstalledTrigger::Events { filters } => {
            let filter: EventFilter = serde_json::from_value(filters.clone())?;
            ActionTrigger::Events {
                filters: EventFilters::try_from(vec![filter])?,
            }
        }
    })
}

/// A stored trigger as the template that made it wrote it. One a template
/// cannot have written reads as something else, so its owner's edit shows.
fn installed_trigger(trigger: &ActionTrigger) -> anyhow::Result<InstalledTrigger> {
    Ok(match trigger {
        ActionTrigger::Cron { schedule, timezone } => InstalledTrigger::Schedule {
            cron: schedule.as_str().to_owned(),
            timezone: *timezone,
        },
        ActionTrigger::Events { filters } => InstalledTrigger::Events {
            filters: match filters.as_slice() {
                [filter] => serde_json::to_value(filter)?,
                _ => serde_json::to_value(filters)?,
            },
        },
        ActionTrigger::Once { .. } | ActionTrigger::Multiple { .. } => InstalledTrigger::Events {
            filters: serde_json::to_value(trigger)?,
        },
    })
}

fn content(routine: &ScheduledAction) -> anyhow::Result<AutomationContent> {
    let program = RoutineProgram::from_task(&routine.task)?;
    let prompt = program.steps.into_iter().find_map(|step| match step {
        Step::Agent(step) => Some(step.instructions),
        Step::Code(_) => None,
    });
    Ok(AutomationContent {
        name: routine.name.clone(),
        prompt: prompt.unwrap_or_default(),
        trigger: installed_trigger(&routine.trigger)?,
    })
}

/// A routine that was never saved.
pub(crate) fn new_routine(
    owner: &RoxUserIdStr<'static>,
    bot_id: BotId,
    automation: &NewAutomation,
) -> anyhow::Result<ScheduledAction> {
    let now = Utc::now();
    let trigger = trigger(&automation.content.trigger)?;
    let task = task(bot_id, automation);
    RoutineProgram::from_task(&task)?.validate()?;
    let is_event = trigger.event_filters().is_some();
    Ok(ScheduledAction {
        id: Some(automation.id),
        owner: Owner::User(owner.clone()),
        name: automation.content.name.clone(),
        kind: ActionKind::Agent,
        created_at: now,
        updated_at: now,
        configuration_revision: ConfigurationRevision::INITIAL,
        event_activated_at: is_event.then_some(now),
        next_run_at: trigger.first_run_at(now, |_| false),
        trigger,
        task,
        claimed: None,
        enabled: false,
        run_visibility: RunVisibility::default(),
        template_id: None,
        appearance: EntityAppearance::default(),
        suggestion_id: None,
        description: String::new(),
        sub_routine: None,
        bot: Some(BotRoutine {
            block_reasons: block_reasons(&automation.blocks),
            ..BotRoutine::new(bot_id)
        }),
    })
}

impl<Repo: ScheduledActionRepo> RoutineAutomations<Repo> {
    async fn write_one(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        automation: &NewAutomation,
    ) -> anyhow::Result<()> {
        let new = new_routine(owner, bot_id, automation)?;
        let Some(stored) = self.routines.get_action(&automation.id).await? else {
            let created = self.routines.create_action(new, None).await?;
            // Under another id a repeat would add the automation once more.
            anyhow::ensure!(
                created.id == Some(automation.id),
                "the routine was not stored under its own id"
            );
            return Ok(());
        };

        let is_the_bots = stored.owner.is_user(owner)
            && stored.bot.as_ref().is_some_and(|bot| bot.bot_id == bot_id);
        anyhow::ensure!(
            is_the_bots,
            "the automation's id belongs to another routine"
        );
        if content(&stored)? == automation.content {
            return Ok(());
        }

        // Set before what it does changes, so that never runs unblocked.
        let missing = BlockReason::MissingConnection;
        let scope = BlockScope::Routine(automation.id);
        if automation
            .blocks
            .contains(&AutomationBlock::MissingConnection)
        {
            self.bots.add_reason(&scope, missing).await?;
        } else {
            self.bots.clear_reason(&scope, missing).await?;
        }
        let replaced = ScheduledAction {
            name: new.name,
            trigger: new.trigger,
            task: new.task,
            enabled: false,
            next_run_at: new.next_run_at,
            event_activated_at: new.event_activated_at,
            configuration_revision: stored.configuration_revision.next()?,
            // The store adds the dry run this asks for and no other reason.
            bot: new.bot,
            ..stored
        };
        self.routines.update_action(replaced, None, None).await?;
        Ok(())
    }

    async fn contents(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> anyhow::Result<BTreeMap<Uuid, AutomationContent>> {
        let ids = self.bots.routines_of_bot(owner, bot_id).await?;
        let routines = self.routines.get_actions_by_ids(&ids).await?;
        routines
            .iter()
            .map(|routine| {
                let id = routine.id.context("a stored routine has no id")?;
                Ok((id, content(routine)?))
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl<Repo: ScheduledActionRepo> BotAutomations for RoutineAutomations<Repo> {
    async fn write(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        automations: &[NewAutomation],
    ) -> Result<(), PortError> {
        for automation in automations {
            self.write_one(owner, bot_id, automation)
                .await
                .map_err(failed("writing an automation"))?;
        }
        Ok(())
    }

    async fn list(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<BTreeMap<Uuid, AutomationContent>, PortError> {
        self.contents(owner, bot_id)
            .await
            .map_err(failed("reading automations"))
    }
}
