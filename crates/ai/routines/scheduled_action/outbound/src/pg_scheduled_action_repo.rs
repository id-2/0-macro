use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use entity_kind::{EntityAppearance, EntityType};
use entity_registry_core::BotFacts;
use entity_registry_db_utils::{
    InsertOutcome, NewEntityRecord, OwnedEntityRegistrar, RegisteredEntityType, WriteOutcome,
    delete_entity,
};
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::{Uuid, generate_uuid_v7};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use std::collections::HashMap;
use std::str::FromStr;

use crate::stored_json::without_nul;
use bot_id::BotId;
use scheduled_action_core::appearance::{AppearanceChooser, AppearanceSet};
use scheduled_action_core::block_reasons::{BlockReason, BotRoutine};
use scheduled_action_core::event_runs::{ClaimToken, ConfigurationRevision};
use scheduled_action_core::event_trigger::ActionTrigger;
use scheduled_action_core::flow::{FlowBinding, FlowLayoutUpdate, FlowOrder};
use scheduled_action_core::models::{
    ActionExecutionRecord, ActionKind, ActionPolicyError, AlreadyRunningError, CreatedRoutine,
    MAX_ACTION_TIME, MAX_ACTIVE_SUB_ROUTINES, RunHistory, RunningRun, Schedule, ScheduledAction,
    SubRoutine, SubRoutineKey,
};
use scheduled_action_core::ports::{ScheduledActionRepo, SubRoutines};
use scheduled_action_core::routine_limit::RoutineLimit;

mod flow;
mod sub_routines;
mod trials;

#[cfg(test)]
pub(crate) mod test;

/// PostgreSQL scheduled-action store.
///
/// Create registers the recorded owner and that owner's direct grants through
/// `registrar`. Lookup, update, and delete address a row by id; `owner` is who
/// the routine runs as, not an authorization predicate.
pub struct PgScheduledActionRepo<B> {
    pool: PgPool,
    registrar: OwnedEntityRegistrar<B>,
}

impl<B: BotFacts> PgScheduledActionRepo<B> {
    /// Persist actions in `pool`, registering each created owner through `registrar`.
    pub fn new(pool: PgPool, registrar: OwnedEntityRegistrar<B>) -> Self {
        Self { pool, registrar }
    }
}

fn parse_timezone(s: &str) -> Result<Tz> {
    Tz::from_str(s).map_err(|e| anyhow::anyhow!("invalid timezone: {e}"))
}

/// A stored routine's trigger when it can have schedules; `None` when it only
/// watches events.
pub(crate) fn stored_schedule(
    trigger_type: &str,
    schedule: Option<String>,
    timezone: Option<String>,
    trigger_config: Option<Value>,
) -> Result<Option<ActionTrigger>> {
    Ok(match trigger_type {
        "cron" => Some(ActionTrigger::Cron {
            schedule: Schedule::from_cron(schedule.context("cron schedule missing")?)?,
            timezone: parse_timezone(&timezone.context("cron timezone missing")?)?,
        }),
        "once" | "multiple" => Some(serde_json::from_value(
            trigger_config.context("routine triggers missing")?,
        )?),
        _ => None,
    })
}

/// A stored routine's trigger.
pub(crate) fn stored_trigger(
    trigger_type: &str,
    schedule: Option<String>,
    timezone: Option<String>,
    event_filters: Option<Value>,
    trigger_config: Option<Value>,
) -> Result<ActionTrigger> {
    if trigger_type == "events" {
        return Ok(ActionTrigger::Events {
            filters: serde_json::from_value(event_filters.context("event filters missing")?)?,
        });
    }
    stored_schedule(trigger_type, schedule, timezone, trigger_config)?
        .with_context(|| format!("unknown action trigger: {trigger_type}"))
}

fn parse_kind(s: &str) -> Result<ActionKind> {
    match s {
        "Agent" => Ok(ActionKind::Agent),
        other => bail!("unknown action kind: {other}"),
    }
}

fn kind_to_str(kind: &ActionKind) -> &'static str {
    match kind {
        ActionKind::Agent => "Agent",
    }
}

/// A stored look; none is the default look.
fn stored_appearance(stored: Option<Value>) -> Result<EntityAppearance> {
    Ok(stored
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default())
}

/// One mapping for every action query, including management and dispatch.
pub(crate) struct ActionRow {
    pub(crate) id: Uuid,
    pub(crate) owner: String,
    pub(crate) name: String,
    pub(crate) schedule: Option<String>,
    pub(crate) kind: String,
    pub(crate) timezone: Option<String>,
    pub(crate) task: Value,
    pub(crate) claimed: Option<DateTime<Utc>>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) next_run_at: Option<DateTime<Utc>>,
    pub(crate) enabled: bool,
    pub(crate) trigger_type: String,
    pub(crate) event_filters: Option<Value>,
    pub(crate) trigger_config: Option<Value>,
    pub(crate) configuration_revision: i64,
    pub(crate) event_activated_at: Option<DateTime<Utc>>,
    pub(crate) run_visibility: String,
    pub(crate) template_id: Option<Uuid>,
    pub(crate) appearance: Option<sqlx::types::Json<EntityAppearance>>,
    pub(crate) suggestion_id: Option<Uuid>,
    pub(crate) description: String,
    pub(crate) parent_id: Option<Uuid>,
    pub(crate) created_by_run_id: Option<Uuid>,
    pub(crate) child_key: Option<String>,
    pub(crate) paused_by_parent: bool,
    pub(crate) bot_id: Option<Uuid>,
    pub(crate) bot_priority: String,
    pub(crate) bot_quiet: bool,
    pub(crate) block_reasons: Vec<String>,
}

/// The bot side of a stored routine. A reason this build doesn't know still
/// blocks in SQL; here it is an error, never dropped as if nothing blocked.
pub(crate) fn stored_bot(
    bot_id: Option<Uuid>,
    priority: &str,
    quiet: bool,
    reasons: &[String],
) -> Result<Option<BotRoutine>> {
    let Some(bot_id) = bot_id else {
        return Ok(None);
    };
    let block_reasons = reasons
        .iter()
        .map(|reason| {
            reason
                .parse()
                .map_err(|_| anyhow::anyhow!("unknown routine block reason {reason:?}"))
        })
        .collect::<Result<_>>()?;
    Ok(Some(BotRoutine {
        bot_id: BotId::new_from_uuid(bot_id),
        priority: priority
            .parse()
            .map_err(|_| anyhow::anyhow!("unknown routine priority {priority:?}"))?,
        quiet,
        block_reasons,
    }))
}

impl TryFrom<ActionRow> for ScheduledAction {
    type Error = anyhow::Error;

    fn try_from(row: ActionRow) -> Result<Self> {
        let sub_routine = match (row.parent_id, row.created_by_run_id) {
            (Some(parent_id), Some(created_by_run_id)) => Some(SubRoutine {
                parent_id,
                created_by_run_id,
                key: row
                    .child_key
                    .as_deref()
                    .map(SubRoutineKey::new)
                    .transpose()?,
                paused_by_parent: row.paused_by_parent,
            }),
            (None, _) => None,
            (Some(_), None) => bail!("sub-routine without the run that created it"),
        };
        let trigger = stored_trigger(
            &row.trigger_type,
            row.schedule,
            row.timezone,
            row.event_filters,
            row.trigger_config,
        )?;
        Ok(Self {
            id: Some(row.id),
            owner: Owner::from_principal_str(&row.owner)?,
            name: row.name,
            trigger,
            kind: parse_kind(&row.kind)?,
            created_at: row.created_at,
            updated_at: row.updated_at,
            task: row.task,
            claimed: row.claimed,
            next_run_at: row.next_run_at,
            enabled: row.enabled,
            run_visibility: row.run_visibility.parse().map_err(|_| {
                anyhow::anyhow!(
                    "unknown scheduled_action run_visibility {:?}",
                    row.run_visibility
                )
            })?,
            configuration_revision: ConfigurationRevision::try_from(row.configuration_revision)?,
            event_activated_at: row.event_activated_at,
            template_id: row.template_id,
            appearance: row.appearance.map(|value| value.0).unwrap_or_default(),
            suggestion_id: row.suggestion_id,
            description: row.description,
            sub_routine,
            bot: stored_bot(
                row.bot_id,
                &row.bot_priority,
                row.bot_quiet,
                &row.block_reasons,
            )?,
        })
    }
}

struct TriggerColumns {
    trigger_type: &'static str,
    schedule: Option<String>,
    timezone: Option<String>,
    event_filters: Option<Value>,
    trigger_config: Option<Value>,
}

impl TryFrom<&ActionTrigger> for TriggerColumns {
    type Error = anyhow::Error;

    fn try_from(trigger: &ActionTrigger) -> Result<Self> {
        match trigger {
            ActionTrigger::Cron { schedule, timezone } => Ok(Self {
                trigger_type: "cron",
                schedule: Some(schedule.as_str().to_owned()),
                timezone: Some(timezone.to_string()),
                event_filters: None,
                trigger_config: None,
            }),
            ActionTrigger::Events { filters } => Ok(Self {
                trigger_type: "events",
                schedule: None,
                timezone: None,
                event_filters: Some(serde_json::to_value(filters)?),
                trigger_config: None,
            }),
            ActionTrigger::Once { .. } => Ok(Self {
                trigger_type: "once",
                schedule: None,
                timezone: None,
                event_filters: None,
                trigger_config: Some(serde_json::to_value(trigger)?),
            }),
            ActionTrigger::Multiple { .. } => Ok(Self {
                trigger_type: "multiple",
                schedule: None,
                timezone: None,
                event_filters: trigger
                    .event_filters()
                    .map(serde_json::to_value)
                    .transpose()?,
                trigger_config: Some(serde_json::to_value(trigger)?),
            }),
        }
    }
}

/// Refuse a write that would make routine `id` one more active routine than
/// `owner`'s limit allows. The transaction-scoped lock serializes one owner's
/// activations, so two concurrent writes can't both take the last slot. The
/// count repeats the partial index `scheduled_action_active_owner_idx`
/// predicate verbatim and stops at `limit.max_active()` via `LIMIT`, so
/// finished one-time routines and paused routines are never scanned.
async fn check_active_limit(
    conn: &mut PgConnection,
    owner: &str,
    id: Uuid,
    limit: RoutineLimit,
) -> Result<()> {
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *conn)
        .await?;
    sqlx::query!(
        "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1, 0))",
        format!("scheduled-action-active:{owner}")
    )
    .fetch_one(&mut *conn)
    .await?;
    let active = sqlx::query_scalar!(
        r#"
        SELECT count(*) AS "active!"
        FROM (
            SELECT 1
            FROM scheduled_action
            WHERE owner = $1
              AND id <> $2
              AND enabled
              AND (event_filters IS NOT NULL OR next_run_at IS NOT NULL)
            LIMIT $3
        ) AS active
        "#,
        owner,
        id,
        i64::from(limit.max_active()),
    )
    .fetch_one(&mut *conn)
    .await?;
    if active >= i64::from(limit.max_active()) {
        return Err(ActionPolicyError::RoutineLimitReached(limit).into());
    }
    Ok(())
}

/// Whether `action` belongs to a paused bot. The bot's row is held until the
/// transaction ends, so a pause that begins meanwhile waits, and then finds
/// the routine this transaction writes.
async fn is_of_paused_bot(conn: &mut PgConnection, action: &ScheduledAction) -> Result<bool> {
    let Some(bot) = &action.bot else {
        return Ok(false);
    };
    let paused = sqlx::query_scalar!(
        r#"SELECT paused_at IS NOT NULL AS "paused!" FROM bots WHERE id = $1 FOR SHARE"#,
        bot.bot_id.as_uuid(),
    )
    .fetch_optional(conn)
    .await?;
    Ok(paused.unwrap_or(false))
}

/// Write `action`'s configuration over row `id`, fenced to the revision it
/// was read at and to runs no longer in flight. What blocks the routine is
/// written on its own ([`crate::pg_bot_routines`]), as it changes while
/// `action` is being edited: only an edit that sends it back to be tried out
/// adds that reason here, so what it now does never runs before it is, and so
/// does one that gives it to a bot `of_paused_bot`.
async fn update_row(
    conn: &mut PgConnection,
    action: &ScheduledAction,
    id: Uuid,
    spawned_by: Option<Uuid>,
    of_paused_bot: bool,
) -> Result<ActionRow> {
    let trigger = TriggerColumns::try_from(&action.trigger)?;
    let kind = kind_to_str(&action.kind);
    let row = sqlx::query_as!(
        ActionRow,
        r#"
        UPDATE scheduled_action
        SET name = $1,
            schedule = $2,
            kind = $3,
            timezone = $4,
            task = $5,
            next_run_at = $6,
            enabled = $7,
            trigger_type = $8,
            event_filters = $9,
            configuration_revision = $10,
            event_activated_at = $11,
            trigger_config = $14,
            run_visibility = $15,
            description = $16,
            paused_by_parent = $17,
            created_by_run_id = CASE
                WHEN parent_id IS NULL THEN created_by_run_id
                ELSE COALESCE($18, created_by_run_id)
            END,
            bot_id = $19,
            block_reasons = CASE
                WHEN $20 AND NOT 'awaiting_dry_run' = ANY(block_reasons)
                    THEN array_append(block_reasons, 'awaiting_dry_run')
                ELSE block_reasons
            END || CASE
                WHEN $21 AND NOT 'bot_paused' = ANY(block_reasons)
                    THEN ARRAY['bot_paused']
                ELSE '{}'::text[]
            END,
            updated_at = now()
        WHERE id = $12
          AND configuration_revision = $10::bigint - 1
          AND (
              claimed IS NULL OR claimed < $13
              OR (
                  NOT $7 AND name = $1 AND kind = $3 AND task = $5
                  AND trigger_type = $8
                  AND schedule IS NOT DISTINCT FROM $2
                  AND timezone IS NOT DISTINCT FROM $4
                  AND event_filters IS NOT DISTINCT FROM $9
                  AND trigger_config IS NOT DISTINCT FROM $14
                  AND run_visibility = $15
                  AND description = $16
              )
          )
        RETURNING id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                  updated_at, next_run_at, enabled, trigger_type, event_filters,
                  configuration_revision, event_activated_at, trigger_config, run_visibility, template_id, appearance AS "appearance: _", suggestion_id,
               description, parent_id, created_by_run_id, child_key, paused_by_parent,
               bot_id, bot_priority, bot_quiet, block_reasons
        "#,
        action.name,
        trigger.schedule,
        kind,
        trigger.timezone,
        action.task,
        action.next_run_at,
        action.enabled,
        trigger.trigger_type,
        trigger.event_filters,
        action.configuration_revision.get(),
        action.event_activated_at,
        id,
        Utc::now() - MAX_ACTION_TIME,
        trigger.trigger_config,
        <&str>::from(action.run_visibility),
        action.description,
        action
            .sub_routine
            .as_ref()
            .is_some_and(|link| link.paused_by_parent),
        spawned_by,
        action.bot.as_ref().map(|bot| bot.bot_id.as_uuid()),
        action
            .bot
            .as_ref()
            .is_some_and(|bot| bot.is_blocked_by(BlockReason::AwaitingDryRun)),
        of_paused_bot,
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ActionPolicyError::UpdateConflict)?;
    Ok(row)
}

/// Store the new configuration and map in one transaction. Acquire the
/// activation and bot locks in the same order as ordinary configuration writes.
async fn save_configuration(
    pool: &PgPool,
    action: ScheduledAction,
    activation: Option<RoutineLimit>,
    spawned_by: Option<Uuid>,
    order: Option<FlowOrder>,
) -> Result<ScheduledAction> {
    let Some(id) = action.id else {
        bail!("cannot update action without id");
    };
    let mut tx = pool.begin().await?;
    if let Some(limit) = activation {
        check_active_limit(&mut tx, &action.owner.principal_id(), id, limit).await?;
    }
    let of_paused_bot = is_of_paused_bot(&mut tx, &action).await?;
    let binding = flow::prepare(
        &mut tx,
        id,
        action.configuration_revision.get(),
        &action.task,
        order.as_ref(),
    )
    .await?;
    let row = update_row(&mut tx, &action, id, spawned_by, of_paused_bot).await?;
    let updated = ScheduledAction::try_from(row)?;
    if let Some(binding) = binding {
        flow::persist(&mut tx, &binding).await?;
    }
    tx.commit().await?;
    Ok(updated)
}

impl<B: BotFacts + 'static> ScheduledActionRepo for PgScheduledActionRepo<B> {
    async fn create_action(
        &self,
        action: ScheduledAction,
        activation: Option<RoutineLimit>,
    ) -> Result<ScheduledAction> {
        let id = action.id.unwrap_or_else(generate_uuid_v7);
        let owner = action.owner.principal_id();
        let trigger = TriggerColumns::try_from(&action.trigger)?;
        let kind = kind_to_str(&action.kind);

        let mut tx = self.pool.begin().await?;
        if let Some(limit) = activation {
            check_active_limit(&mut tx, &owner, id, limit).await?;
        }
        if let Some(link) = &action.sub_routine {
            sub_routines::admit_child(&mut tx, link.parent_id).await?;
        }
        let link = action.sub_routine.as_ref();
        let mut reasons: Vec<String> = action
            .bot
            .iter()
            .flat_map(|bot| &bot.block_reasons)
            .map(|reason| reason.as_str().to_owned())
            .collect();
        let paused = BlockReason::BotPaused.as_str().to_owned();
        if is_of_paused_bot(&mut tx, &action).await? && !reasons.contains(&paused) {
            reasons.push(paused);
        }
        // A new routine's look, its template's or an agent's pick, is not its
        // owner's choice yet, and no agent has changed it. Replicas built
        // before these columns leave them NULL, which `set_appearance` reads
        // as a routine from before them.
        let row = sqlx::query_as!(
            ActionRow,
            r#"
            INSERT INTO scheduled_action
                (id, owner, name, schedule, kind, timezone, task, next_run_at, enabled,
                 trigger_type, event_filters, configuration_revision, event_activated_at, trigger_config,
                 run_visibility, template_id, appearance, suggestion_id, description,
                 parent_id, created_by_run_id, child_key, paused_by_parent,
                 appearance_chosen_by_owner, appearance_changes_by_agent, bot_id, block_reasons)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                    $19, $20, $21, $22, $23, false, 0, $24, $25)
            RETURNING id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                      updated_at, next_run_at, enabled, trigger_type, event_filters,
                      configuration_revision, event_activated_at, trigger_config, run_visibility, template_id,
                      appearance AS "appearance: _", suggestion_id, description,
                      parent_id, created_by_run_id, child_key, paused_by_parent,
                      bot_id, bot_priority, bot_quiet, block_reasons
            "#,
            id,
            owner,
            action.name,
            trigger.schedule,
            kind,
            trigger.timezone,
            action.task,
            action.next_run_at,
            action.enabled,
            trigger.trigger_type,
            trigger.event_filters,
            action.configuration_revision.get(),
            action.event_activated_at,
            trigger.trigger_config,
            <&str>::from(action.run_visibility),
            action.template_id,
            sqlx::types::Json(&action.appearance) as _,
            action.suggestion_id,
            action.description,
            link.map(|link| link.parent_id),
            link.map(|link| link.created_by_run_id),
            link.and_then(|link| link.key.as_ref()).map(SubRoutineKey::as_str),
            link.is_some_and(|link| link.paused_by_parent),
            action.bot.as_ref().map(|bot| bot.bot_id.as_uuid()),
            &reasons,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(sub_routines::key_taken)?;

        let created = ScheduledAction::try_from(row)?;
        if let Some(binding) =
            FlowBinding::initial(id, created.configuration_revision.get(), &created.task)
        {
            flow::persist(&mut tx, &binding).await?;
        }
        // Saving a routine from the owner's suggestion moves it, and its
        // card, to saved.
        if let Some(suggestion) = action.suggestion_id {
            super::pg_suggestion_repo::save(
                &mut tx,
                owner.as_ref(),
                suggestion,
                id,
                chrono::Utc::now(),
            )
            .await?;
        }
        match self
            .registrar
            .register_owned_entity(
                &mut tx,
                NewEntityRecord::new(
                    id,
                    RegisteredEntityType::ScheduledAction,
                    created.owner.clone(),
                ),
            )
            .await
            .map_err(|error| {
                anyhow::anyhow!("failed to register scheduled action owner: {error:#}")
            })? {
            InsertOutcome::Inserted | InsertOutcome::AlreadyRegistered => {}
        }
        tx.commit().await?;
        Ok(created)
    }

    async fn get_owned_actions(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> Result<Vec<ScheduledAction>> {
        let owner = owner.to_string();
        let rows = sqlx::query_as!(
            ActionRow,
            r#"
            SELECT id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                   updated_at, next_run_at, enabled, trigger_type, event_filters,
                   configuration_revision, event_activated_at, trigger_config, run_visibility, template_id, appearance AS "appearance: _", suggestion_id,
                   description, parent_id, created_by_run_id, child_key, paused_by_parent,
                   bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action
            WHERE owner = $1
            "#,
            owner,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(ScheduledAction::try_from).collect()
    }

    async fn get_actions_by_ids(&self, ids: &[Uuid]) -> Result<Vec<ScheduledAction>> {
        let rows = sqlx::query_as!(
            ActionRow,
            r#"
            SELECT id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                   updated_at, next_run_at, enabled, trigger_type, event_filters, trigger_config,
                   configuration_revision, event_activated_at, run_visibility, template_id, appearance AS "appearance: _", suggestion_id,
                   description, parent_id, created_by_run_id, child_key, paused_by_parent,
                   bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action
            WHERE id = ANY($1)
            "#,
            ids,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(ScheduledAction::try_from).collect()
    }

    async fn get_action(&self, id: &Uuid) -> Result<Option<ScheduledAction>> {
        sqlx::query_as!(
            ActionRow,
            r#"
            SELECT id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                   updated_at, next_run_at, enabled, trigger_type, event_filters,
                   configuration_revision, event_activated_at, trigger_config, run_visibility, template_id, appearance AS "appearance: _", suggestion_id,
                   description, parent_id, created_by_run_id, child_key, paused_by_parent,
                   bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action
            WHERE id = $1
            "#,
            *id,
        )
        .fetch_optional(&self.pool)
        .await?
        .map(ScheduledAction::try_from)
        .transpose()
    }

    async fn get_next_unclaimed_actions(&self, limit: i64) -> Result<Vec<ScheduledAction>> {
        let stale_threshold = Utc::now() - MAX_ACTION_TIME;
        let rows = sqlx::query_as!(
            ActionRow,
            r#"
            SELECT id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                   updated_at, next_run_at, enabled, trigger_type, event_filters,
                   configuration_revision, event_activated_at, trigger_config, run_visibility, template_id, appearance AS "appearance: _", suggestion_id,
                   description, parent_id, created_by_run_id, child_key, paused_by_parent,
                   bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action
            WHERE enabled AND trigger_type IN ('cron', 'once', 'multiple') AND next_run_at IS NOT NULL
              AND block_reasons = '{}'
              AND (claimed IS NULL OR claimed < $1)
              AND (postponed_until IS NULL OR postponed_until <= now())
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = scheduled_action.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = scheduled_action.owner))
              )
            ORDER BY next_run_at ASC, id ASC
            LIMIT $2
            "#,
            stale_threshold,
            limit,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(ScheduledAction::try_from).collect()
    }

    async fn update_action(
        &self,
        action: ScheduledAction,
        activation: Option<RoutineLimit>,
        spawned_by: Option<Uuid>,
    ) -> Result<ScheduledAction> {
        save_configuration(&self.pool, action, activation, spawned_by, None).await
    }

    async fn update_ordered_action(
        &self,
        action: ScheduledAction,
        activation: Option<RoutineLimit>,
        order: FlowOrder,
    ) -> Result<ScheduledAction> {
        if action.enabled {
            return Err(ActionPolicyError::UpdateConflict.into());
        }
        save_configuration(&self.pool, action, activation, None, Some(order)).await
    }

    async fn get_flow(&self, id: Uuid, revision: Option<i64>) -> Result<FlowBinding> {
        flow::open(&self.pool, id, revision, None).await
    }

    async fn set_flow_layout(&self, id: Uuid, update: FlowLayoutUpdate) -> Result<FlowBinding> {
        flow::open(&self.pool, id, None, Some(update)).await
    }

    async fn set_appearance(
        &self,
        change: scheduled_action_core::appearance::ChangeAppearance,
    ) -> Result<AppearanceSet> {
        let owners = change.chooser == AppearanceChooser::Owner;
        let mut tx = self.pool.begin().await?;
        let stored = sqlx::query!(
            r#"
            SELECT appearance, appearance_chosen_by_owner, appearance_changes_by_agent
            FROM scheduled_action
            WHERE id = $1
            FOR UPDATE
            "#,
            change.id,
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ActionPolicyError::NotFound)?;
        let previous = stored_appearance(stored.appearance)?;
        // A routine from before these columns, or one a replica built before
        // them created, holds NULL; only the appearance endpoint and templates
        // set a look then, so a look it has is kept as its owner's. And a
        // replica built before them changes the look for the owner without
        // marking it, but records each change in the routine's activity, as
        // this code does for both choosers: changes beyond the agent's are the
        // owner's. The activity is read in a statement of its own once the
        // row is locked, so it holds a change that committed while this
        // waited for the lock. Only an agent's pick reads it: the owner's
        // choice is stored as theirs either way.
        let chosen_by_owner = stored.appearance_chosen_by_owner == Some(true)
            || (stored.appearance_chosen_by_owner.is_none() && !previous.is_default())
            || (!owners
                && activity_outbound::pg_activity_repo::appearance_changes_exceed(
                    &mut *tx,
                    EntityType::ScheduledAction,
                    &change.id.to_string(),
                    u32::try_from(stored.appearance_changes_by_agent.unwrap_or(0)).unwrap_or(0),
                )
                .await?);
        // An agent's pick never replaces the owner's choice.
        if chosen_by_owner && !owners {
            return Ok(AppearanceSet::Kept { current: previous });
        }
        let activity = change.activity(&previous);
        // The owner choosing the look it already has still makes it theirs.
        if activity.is_none() && (chosen_by_owner || !owners) {
            return Ok(AppearanceSet::Kept { current: previous });
        }
        let appearance = serde_json::to_value(&change.appearance)?;
        let agents_change = i32::from(!owners && activity.is_some());
        sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET appearance = $2,
                appearance_chosen_by_owner = $3,
                appearance_changes_by_agent = COALESCE(appearance_changes_by_agent, 0) + $4
            WHERE id = $1
            "#,
            change.id,
            appearance,
            chosen_by_owner || owners,
            agents_change,
        )
        .execute(&mut *tx)
        .await?;
        let Some(activity) = activity else {
            tx.commit().await?;
            return Ok(AppearanceSet::Kept { current: previous });
        };
        activity_outbound::pg_activity_repo::insert_activities(&mut *tx, &[activity]).await?;
        tx.commit().await?;
        Ok(AppearanceSet::Changed { previous })
    }

    async fn delete_action(&self, id: &Uuid) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        // A routine's sub-routines go with it. The foreign key would cascade
        // their rows, but not their grants or registry entries.
        let deleted = sqlx::query_scalar!(
            r#"
            DELETE FROM scheduled_action
            WHERE id = $1 OR parent_id = $1
            RETURNING id
            "#,
            *id,
        )
        .fetch_all(&mut *tx)
        .await?;
        entity_access_db_utils::delete_entity_access_rows(&mut tx, id, EntityType::ScheduledAction)
            .await
            .context("failed to delete scheduled action grants")?;

        if !deleted.is_empty() {
            let entities: Vec<_> = deleted
                .iter()
                .map(|deleted| (EntityType::ScheduledAction, deleted.to_string()))
                .collect();
            activity_outbound::pg_activity_repo::purge_entities(&mut *tx, &entities).await?;
        }
        for deleted in deleted {
            if deleted != *id {
                entity_access_db_utils::delete_entity_access_rows(
                    &mut tx,
                    &deleted,
                    EntityType::ScheduledAction,
                )
                .await
                .context("failed to delete sub-routine grants")?;
            }
            match delete_entity(&mut tx, deleted).await? {
                WriteOutcome::Applied | WriteOutcome::NotFound => {}
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn claim_action(
        &self,
        id: &Uuid,
        revision: ConfigurationRevision,
        expected_next_run_at: Option<chrono::DateTime<chrono::Utc>>,
    ) -> Result<ClaimToken> {
        let token = ClaimToken::generate();
        let now = Utc::now();
        let stale_threshold = now - MAX_ACTION_TIME;

        // Closing an account commits before its routines are deleted, so until
        // they are gone every way to start one refuses a closed account's.
        let result = sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET claimed = $1, claim_token = $4, updated_at = now()
            WHERE id = $2
              AND configuration_revision = $5
              AND next_run_at IS NOT DISTINCT FROM $6
              AND block_reasons = '{}'
              AND (claimed IS NULL OR claimed < $3)
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = scheduled_action.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = scheduled_action.owner))
              )
            "#,
            now,
            *id,
            stale_threshold,
            token.as_uuid(),
            revision.get(),
            expected_next_run_at,
        )
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(anyhow::Error::new(AlreadyRunningError { action_id: *id }));
        }

        Ok(token)
    }

    async fn claim_dry_run(
        &self,
        id: &Uuid,
        revision: ConfigurationRevision,
    ) -> Result<ClaimToken> {
        let mut conn = self.pool.acquire().await?;
        trials::claim(&mut conn, id, revision).await
    }

    async fn admit_trial(
        &self,
        id: Uuid,
        request: scheduled_action_core::dry_run::TrialRequest,
        definition: scheduled_action_core::dry_run::DefinitionDigest,
        started_at: DateTime<Utc>,
    ) -> Result<scheduled_action_core::dry_run::TrialAdmission> {
        trials::admit(&self.pool, id, request, definition, started_at).await
    }

    async fn replay_trial(
        &self,
        id: Uuid,
        request: scheduled_action_core::dry_run::TrialRequest,
    ) -> Result<Option<Uuid>> {
        let mut conn = self.pool.acquire().await?;
        trials::replay(&mut conn, id, request).await
    }

    async fn find_trial(
        &self,
        id: Uuid,
        run: Option<Uuid>,
    ) -> Result<Option<scheduled_action_core::dry_run::TrialView>> {
        trials::find(&self.pool, id, run).await
    }

    async fn release_action(&self, id: &Uuid, token: ClaimToken) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET claimed = NULL, claim_token = NULL, updated_at = now()
            WHERE id = $1 AND claim_token = $2
            "#,
            *id,
            token.as_uuid(),
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn create_execution_record(&self, record: ActionExecutionRecord) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO action_execution_record (id, action_id, resource_id, start_time, end_time, is_success, result)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            record.id.unwrap_or_else(generate_uuid_v7),
            record.action_id,
            record.resource_id,
            record.start_time,
            record.end_time,
            record.is_success,
            without_nul(record.result),
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn get_execution_records(&self, action_id: &Uuid) -> Result<Vec<ActionExecutionRecord>> {
        let rows = sqlx::query!(
            r#"
            SELECT id, action_id, resource_id, start_time, end_time, is_success, result, created_at
            FROM action_execution_record
            WHERE action_id = $1
            ORDER BY start_time DESC
            "#,
            *action_id,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| ActionExecutionRecord {
                id: Some(row.id),
                action_id: row.action_id,
                resource_id: row.resource_id,
                start_time: row.start_time,
                end_time: row.end_time,
                is_success: row.is_success,
                result: row.result,
                created_at: row.created_at,
            })
            .collect())
    }

    async fn run_history(&self, action_id: &Uuid) -> Result<RunHistory> {
        // Runs a trigger's condition skipped didn't run, so they don't count.
        let row = sqlx::query!(
            r#"
            SELECT
                (SELECT start_time FROM action_execution_record
                 WHERE action_id = $1 AND NOT (result ? 'condition')
                 ORDER BY start_time DESC LIMIT 1) AS previous_at,
                (SELECT is_success FROM action_execution_record
                 WHERE action_id = $1 AND NOT (result ? 'condition')
                 ORDER BY start_time DESC LIMIT 1) AS previous_succeeded,
                (SELECT max(start_time) FROM action_execution_record
                 WHERE action_id = $1 AND is_success AND NOT (result ? 'condition'))
                    AS last_succeeded_at
            "#,
            action_id,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(RunHistory {
            previous: row.previous_at.zip(row.previous_succeeded),
            last_succeeded_at: row.last_succeeded_at,
        })
    }

    async fn last_runs(&self, action_ids: &[Uuid]) -> Result<HashMap<Uuid, ActionExecutionRecord>> {
        // One index probe per action on (action_id, start_time DESC).
        let rows = sqlx::query!(
            r#"
            SELECT r.id AS "id!", r.action_id AS "action_id!", r.resource_id,
                   r.start_time AS "start_time!", r.end_time AS "end_time!",
                   r.is_success AS "is_success!", r.result AS "result!",
                   r.created_at AS "created_at!"
            FROM UNNEST($1::uuid[]) AS ids(action_id)
            CROSS JOIN LATERAL (
                SELECT id, action_id, resource_id, start_time, end_time, is_success,
                       result, created_at
                FROM action_execution_record
                WHERE action_execution_record.action_id = ids.action_id
                ORDER BY start_time DESC
                LIMIT 1
            ) AS r
            "#,
            action_ids,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let record = ActionExecutionRecord {
                    id: Some(row.id),
                    action_id: row.action_id,
                    resource_id: row.resource_id,
                    start_time: row.start_time,
                    end_time: row.end_time,
                    is_success: row.is_success,
                    result: row.result,
                    created_at: row.created_at,
                };
                (row.action_id, record)
            })
            .collect())
    }

    async fn update_next_run_at(&self, id: &Uuid) -> Result<()> {
        // Lock through the update so a concurrent trigger replacement cannot
        // receive a firing time derived from the old schedule.
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query!(
            r#"
            SELECT schedule, timezone, trigger_type, trigger_config
            FROM scheduled_action
            WHERE id = $1
            FOR UPDATE
            "#,
            *id,
        )
        .fetch_one(&mut *tx)
        .await?;

        if let Some(trigger) = stored_schedule(
            &row.trigger_type,
            row.schedule,
            row.timezone,
            row.trigger_config,
        )? {
            let next_run_at = trigger.next_run_after(Utc::now());
            sqlx::query!(
                r#"
                    UPDATE scheduled_action
                    SET next_run_at = $1, updated_at = now()
                    WHERE id = $2 AND trigger_type IN ('cron', 'once', 'multiple')
                    "#,
                next_run_at,
                *id,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn update_last_executed(&self, id: &Uuid, executed_at: DateTime<Utc>) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET updated_at = $1
            WHERE id = $2
            "#,
            executed_at,
            *id,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
