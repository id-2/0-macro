//! Durable event admission and fenced execution bookkeeping.
//!
//! Every mutation locks the action before its runs. This serializes admission,
//! configuration changes and manual/event claims without locking other actions.

use bot_id::BotId;
use chrono::{DateTime, Utc};
use entity_kind::EntityAppearance;
use model_owner::Owner;
use rootcause::{Report, bail};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::{Uuid, generate_uuid_v7};
use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Transaction};

use crate::pg_scheduled_action_repo::stored_bot;
use crate::stored_json::without_nul;
use scheduled_action_core::dry_run::RecentEvents;
use scheduled_action_core::event_runs::{
    AdmissionResult, AuthorizedEventRun, CancellationReason, CandidateActionPage, ClaimToken,
    ClaimedEventRun, ConfigurationRevision, EventActionConfiguration, EventRunKey, EventRunOutcome,
    EventRunRepository, FinalizationResult, FinalizeEventRun, PageSize, PendingEventRun,
};
use scheduled_action_core::event_trigger::{ActionTrigger, EventId, EventReference, EventSource};
use scheduled_action_core::models::{ActionExecutionRecord, MAX_ACTION_TIME, ScheduledAction};
use scheduled_action_core::models::{SubRoutine, SubRoutineKey};
use scheduled_action_core::run_lifecycle::MAX_QUEUED_EVENTS;

#[cfg(test)]
mod test;

/// PostgreSQL implementation of the durable queue port. Authorization is the
/// caller's responsibility; selectors and queue entries are not access grants.
#[derive(Clone)]
pub struct PgEventRunRepo {
    pool: PgPool,
}

impl PgEventRunRepo {
    /// Construct at the composition root with the shared RoxDB pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct ConfigurationRow {
    action_id: Uuid,
    owner: String,
    enabled: bool,
    configuration_revision: i64,
    event_filters: Value,
    event_activated_at: DateTime<Utc>,
    parent_id: Option<Uuid>,
    bot_id: Option<Uuid>,
}

/// Deliberately excludes persisted content and underlying parser errors.
#[derive(Debug, thiserror::Error)]
enum InvalidConfiguration {
    #[error("invalid_owner")]
    Owner,
    #[error("invalid_revision")]
    Revision,
    #[error("invalid_filters")]
    Filters,
}

impl TryFrom<ConfigurationRow> for EventActionConfiguration {
    type Error = InvalidConfiguration;

    fn try_from(row: ConfigurationRow) -> Result<Self, Self::Error> {
        Ok(Self {
            action_id: row.action_id,
            owner: Owner::from_principal_str(&row.owner)
                .map_err(|_| InvalidConfiguration::Owner)?,
            enabled: row.enabled,
            revision: row
                .configuration_revision
                .try_into()
                .map_err(|_| InvalidConfiguration::Revision)?,
            filters: serde_json::from_value(row.event_filters)
                .map_err(|_| InvalidConfiguration::Filters)?,
            activated_at: row.event_activated_at,
            parent_id: row.parent_id,
            bot: row.bot_id.map(BotId::new_from_uuid),
        })
    }
}

struct PendingRow {
    action_id: Uuid,
    event_id: Uuid,
    configuration_revision: i64,
    event_context: Value,
    retried_since: DateTime<Utc>,
    condition_met: bool,
    traceparent: Option<String>,
}

impl TryFrom<PendingRow> for PendingEventRun {
    type Error = Report;

    fn try_from(mut row: PendingRow) -> Result<Self, Report> {
        row.event_context["event_id"] = json!(row.event_id);
        Ok(Self {
            action_id: row.action_id,
            revision: row.configuration_revision.try_into()?,
            event: serde_json::from_value(row.event_context)?,
            retried_since: row.retried_since,
            condition_met: row.condition_met,
            traceparent: row.traceparent,
        })
    }
}

/// The GitHub event name a delivery's filters narrow on, if it is one.
fn github_event(event: &EventReference) -> Option<&str> {
    match event.source() {
        EventSource::Github(delivery) => Some(delivery.event.as_str()),
        EventSource::Entity { .. } => None,
    }
}

/// All paths use this lock order, including cancellation and maintenance. Skip
/// locked actions rather than holding a worker behind another routine's work.
async fn lock_action(tx: &mut Transaction<'_, Postgres>, action_id: Uuid) -> Result<bool, Report> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM scheduled_action WHERE id = $1 FOR UPDATE SKIP LOCKED",
        action_id,
    )
    .fetch_optional(&mut **tx)
    .await?
    .is_some())
}

impl EventRunRepository for PgEventRunRepo {
    async fn candidate_actions(
        &self,
        event: &EventReference,
        after: Option<Uuid>,
        limit: PageSize,
    ) -> Result<CandidateActionPage, Report> {
        let rows = sqlx::query_as!(
            ConfigurationRow,
            r#"
            SELECT id AS action_id, owner, enabled, configuration_revision,
                   event_filters AS "event_filters!", event_activated_at AS "event_activated_at!",
                   parent_id, bot_id
            FROM scheduled_action
            WHERE enabled AND block_reasons = '{}' AND event_filters IS NOT NULL
              AND ($1::uuid IS NULL OR id > $1)
              AND event_activated_at <= $2
              AND (event_filters @> jsonb_build_array(jsonb_build_object('events', jsonb_build_array($3::text)))
                OR ($6::text IS NOT NULL AND event_filters @> jsonb_build_array(jsonb_build_object('events', jsonb_build_array($6::text)))))
              AND jsonb_path_exists(event_filters,
                  '$[*] ? ((@.events[*] == $event || @.events[*] == $general) && (!exists (@.ids) || @.ids == null || @.ids[*] == $id) && (!exists (@.github.events) || @.github.events[*] == $github_event))',
                  jsonb_build_object('event', $3::text, 'general', $6::text, 'id', $4::text, 'github_event', $7::text))
            ORDER BY id
            LIMIT $5
            "#,
            after,
            event.published_at(),
            event.event_name().as_str(),
            event.entity_id().map(|id| id.to_string()),
            i64::from(limit.get()),
            event.general_event().map(|name| name.as_str()),
            github_event(event),
        )
        .fetch_all(&self.pool)
        .await?;
        let next_after = rows.last().map(|row| row.action_id);
        let mut configurations = Vec::with_capacity(rows.len());
        for row in rows {
            let action_id = row.action_id;
            match row.try_into() {
                Ok(configuration) => configurations.push(configuration),
                Err(error) => tracing::warn!(
                    %action_id,
                    classification = %error,
                    "invalid event configuration skipped"
                ),
            }
        }
        Ok(CandidateActionPage {
            configurations,
            next_after,
        })
    }

    async fn current_configuration(
        &self,
        action_id: Uuid,
    ) -> Result<Option<EventActionConfiguration>, Report> {
        Ok(sqlx::query_as!(
            ConfigurationRow,
            r#"
            SELECT id AS action_id, owner, (enabled AND block_reasons = '{}') AS "enabled!",
                   configuration_revision,
                   event_filters AS "event_filters!", event_activated_at AS "event_activated_at!",
                   parent_id, bot_id
            FROM scheduled_action WHERE id = $1 AND event_filters IS NOT NULL
            "#,
            action_id,
        )
        .fetch_optional(&self.pool)
        .await?
        .map(TryInto::try_into)
        .transpose()?)
    }

    async fn admit(
        &self,
        action_id: Uuid,
        revision: ConfigurationRevision,
        event: &EventReference,
    ) -> Result<AdmissionResult, Report> {
        let mut tx = self.pool.begin().await?;
        // Unlike dispatch, intake must wait: skipping a locked row would permit
        // Kafka acknowledgment without durable admission.
        let belongs_to_bot = sqlx::query_scalar!(
            r#"
            SELECT bot_id IS NOT NULL AS "belongs_to_bot!" FROM scheduled_action
            WHERE id = $1 AND enabled AND block_reasons = '{}' AND event_filters IS NOT NULL
              AND configuration_revision = $2 AND event_activated_at <= $3
              AND jsonb_path_exists(event_filters,
                  '$[*] ? ((@.events[*] == $event || @.events[*] == $general) && (!exists (@.ids) || @.ids == null || @.ids[*] == $id) && (!exists (@.github.events) || @.github.events[*] == $github_event))',
                  jsonb_build_object('event', $4::text, 'general', $6::text, 'id', $5::text, 'github_event', $7::text))
            FOR UPDATE
            "#,
            action_id,
            revision.get(),
            event.published_at(),
            event.event_name().as_str(),
            event.entity_id().map(|id| id.to_string()),
            event.general_event().map(|name| name.as_str()),
            github_event(event),
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(belongs_to_bot) = belongs_to_bot else {
            return Ok(AdmissionResult::Ineligible);
        };
        // The event id is the row's key, not part of its context.
        let mut context = serde_json::to_value(event)?;
        if let Value::Object(fields) = &mut context {
            fields.remove("event_id");
        }
        let inserted = sqlx::query!(
            r#"
            INSERT INTO scheduled_action_event_run (action_id, event_id, configuration_revision, event_context, traceparent)
            VALUES ($1, $2, $3, $4, $5) ON CONFLICT (action_id, event_id) DO NOTHING
            "#,
            action_id,
            event.event_id().as_uuid(),
            revision.get(),
            context,
            scheduled_action_core::trace_context::current(),
        )
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            tx.commit().await?;
            return Ok(AdmissionResult::AlreadyPresent);
        }
        // Kept as dropped rather than left out: the row says so, and the
        // event delivered again stays dropped.
        let dropped = if belongs_to_bot {
            drop_past_queue(&mut tx, action_id, event.event_id()).await?
        } else {
            false
        };
        tx.commit().await?;
        Ok(if dropped {
            AdmissionResult::QueueFull
        } else {
            AdmissionResult::Admitted
        })
    }

    async fn recent_admissions(
        &self,
        action_id: Uuid,
        since: DateTime<Utc>,
        limit: u16,
    ) -> Result<u16, Report> {
        // Event ids are UUIDv7, so "published since" is a range of the
        // primary key (action_id, event_id); finished runs stay as tombstones
        // for the routine's life, and the range keeps the read bounded.
        let count = sqlx::query_scalar!(
            r#"
            SELECT count(*) AS "count!" FROM (
                SELECT 1 FROM scheduled_action_event_run
                WHERE action_id = $1 AND event_id >= $2
                LIMIT $3
            ) recent
            "#,
            action_id,
            first_uuid_v7_at(since),
            i64::from(limit),
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(u16::try_from(count).unwrap_or(limit))
    }

    async fn pending_runs(&self, limit: PageSize) -> Result<Vec<PendingEventRun>, Report> {
        // Expired manual claims may be replaced, but an event claim must first
        // be reconciled to interrupted, even after its action claim expires.
        let rows = sqlx::query_as!(
            PendingRow,
            r#"
            SELECT r.action_id, r.event_id, r.configuration_revision, r.event_context, r.condition_met,
                   GREATEST(r.admitted_at, a.postponed_until) AS "retried_since!", r.traceparent
            FROM scheduled_action a
            CROSS JOIN LATERAL (
                SELECT action_id, event_id, configuration_revision, event_context, condition_met, admitted_at, admission_order, traceparent
                FROM scheduled_action_event_run
                WHERE action_id = a.id AND state = 'pending'
                ORDER BY admission_order LIMIT 1
            ) r
            WHERE a.enabled AND a.block_reasons = '{}' AND a.event_filters IS NOT NULL
              AND a.configuration_revision = r.configuration_revision
              AND (a.claimed IS NULL OR a.claimed < $1)
              AND (a.postponed_until IS NULL OR a.postponed_until <= now())
              AND NOT EXISTS (SELECT 1 FROM scheduled_action_event_run s WHERE s.action_id = a.id AND s.state = 'started')
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = a.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = a.owner))
              )
            ORDER BY r.admission_order
            LIMIT $2 FOR UPDATE OF a SKIP LOCKED
            "#,
            Utc::now() - MAX_ACTION_TIME,
            i64::from(limit.get()),
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn queued_runs(
        &self,
        action_id: Uuid,
        limit: PageSize,
    ) -> Result<Vec<PendingEventRun>, Report> {
        let rows = sqlx::query_as!(
            PendingRow,
            r#"
            SELECT r.action_id, r.event_id, r.configuration_revision, r.event_context, r.condition_met,
                   GREATEST(r.admitted_at, a.postponed_until) AS "retried_since!", r.traceparent
            FROM scheduled_action_event_run r
            JOIN scheduled_action a ON a.id = r.action_id
            WHERE r.action_id = $1 AND r.state = 'pending'
            ORDER BY r.admission_order LIMIT $2
            "#,
            action_id,
            i64::from(limit.get()),
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn join_queued(
        &self,
        action_id: Uuid,
        token: ClaimToken,
        events: &[EventId],
    ) -> Result<Vec<EventId>, Report> {
        let events: Vec<Uuid> = events.iter().map(|event| event.as_uuid()).collect();
        let mut tx = self.pool.begin().await?;
        let claimed = sqlx::query_scalar!(
            "SELECT id FROM scheduled_action WHERE id = $1 AND claim_token = $2 FOR UPDATE",
            action_id,
            token.as_uuid(),
        )
        .fetch_optional(&mut *tx)
        .await?;
        if claimed.is_none() {
            bail!("the run that would take these events no longer holds its claim");
        }
        // Each row keeps the claim of the run that took it.
        let joined = sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action_event_run AS queued
            SET state = 'finished', finished_at = now(), outcome = $4,
                claim_token = run.claim_token, started_at = run.started_at, deadline = run.deadline
            FROM scheduled_action_event_run AS run
            WHERE run.action_id = $1 AND run.claim_token = $2 AND run.state = 'started'
              AND queued.action_id = $1 AND queued.event_id = ANY($3) AND queued.state = 'pending'
            RETURNING queued.event_id
            "#,
            action_id,
            token.as_uuid(),
            &events,
            serde_json::to_value(EventRunOutcome::Cancelled {
                reason: CancellationReason::JoinedRun
            })?,
        )
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        joined
            .into_iter()
            .map(|event| Ok(EventId::try_from(event)?))
            .collect()
    }

    async fn claim(
        &self,
        run: AuthorizedEventRun,
        token: ClaimToken,
        started_at: DateTime<Utc>,
        deadline: DateTime<Utc>,
    ) -> Result<Option<ClaimedEventRun>, Report> {
        if deadline <= started_at
            || deadline <= Utc::now()
            || deadline > started_at + MAX_ACTION_TIME
        {
            bail!(
                "event execution deadline must be in the future and within the action claim lifetime"
            );
        }
        let mut tx = self.pool.begin().await?;
        let key = run.pending.key();
        if !lock_action(&mut tx, key.action_id).await? {
            return Ok(None);
        }
        let action = sqlx::query!(
            r#"
            SELECT id, owner, name, kind, task, created_at, updated_at, enabled, run_visibility, template_id,
                   appearance AS "appearance: Json<EntityAppearance>", suggestion_id,
                   description, parent_id, created_by_run_id, child_key, paused_by_parent,
                   bot_id, bot_priority, bot_quiet, block_reasons,
                   event_filters AS "event_filters!", event_activated_at AS "event_activated_at!"
            FROM scheduled_action
            WHERE id = $1 AND enabled AND block_reasons = '{}'
              AND event_filters IS NOT NULL AND configuration_revision = $2
              AND (claimed IS NULL OR claimed < $3)
              AND NOT EXISTS (SELECT 1 FROM scheduled_action_event_run WHERE action_id = $1 AND state = 'started')
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = scheduled_action.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = scheduled_action.owner))
              )
            "#,
            key.action_id,
            run.pending.revision.get(),
            Utc::now() - MAX_ACTION_TIME,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(action) = action else {
            // Drop only queues rollback. Release the action lock before returning
            // so an immediate SKIP LOCKED reconciliation can observe this action.
            tx.rollback().await?;
            return Ok(None);
        };
        let pending = sqlx::query_as!(
            PendingRow,
            r#"
            SELECT action_id, event_id, configuration_revision, event_context, condition_met,
                   admitted_at AS retried_since, traceparent
            FROM scheduled_action_event_run
            WHERE action_id = $1 AND state = 'pending'
            ORDER BY admission_order LIMIT 1 FOR UPDATE
            "#,
            key.action_id,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(pending) = pending else {
            tx.rollback().await?;
            return Ok(None);
        };
        let pending = PendingEventRun::try_from(pending)?;
        // Bind the authorized snapshot to the actual durable head, not merely
        // to an action ID supplied by a caller.
        if pending.key() != key
            || pending.revision != run.pending.revision
            || pending.event != run.pending.event
        {
            tx.rollback().await?;
            return Ok(None);
        }
        let action = ScheduledAction {
            id: Some(action.id),
            owner: Owner::from_principal_str(&action.owner)?,
            name: action.name,
            trigger: ActionTrigger::Events {
                filters: serde_json::from_value(action.event_filters)?,
            },
            kind: serde_json::from_value(json!(action.kind))?,
            task: action.task,
            created_at: action.created_at,
            updated_at: action.updated_at,
            enabled: action.enabled,
            run_visibility: action.run_visibility.parse().map_err(|_| {
                rootcause::report!(
                    "unknown scheduled_action run_visibility {:?}",
                    action.run_visibility
                )
            })?,
            configuration_revision: pending.revision,
            event_activated_at: Some(action.event_activated_at),
            next_run_at: None,
            claimed: Some(started_at),
            template_id: action.template_id,
            appearance: action
                .appearance
                .map(|v: sqlx::types::Json<EntityAppearance>| v.0)
                .unwrap_or_default(),
            suggestion_id: action.suggestion_id,
            description: action.description,
            sub_routine: match (action.parent_id, action.created_by_run_id) {
                (Some(parent_id), Some(created_by_run_id)) => Some(SubRoutine {
                    parent_id,
                    created_by_run_id,
                    key: action
                        .child_key
                        .as_deref()
                        .map(SubRoutineKey::new)
                        .transpose()?,
                    paused_by_parent: action.paused_by_parent,
                }),
                _ => None,
            },
            bot: stored_bot(
                action.bot_id,
                &action.bot_priority,
                action.bot_quiet,
                &action.block_reasons,
            )
            .map_err(|error| rootcause::report!("{error}"))?,
        };
        sqlx::query!(
            "UPDATE scheduled_action SET claimed = $2, claim_token = $3, updated_at = now() WHERE id = $1",
            key.action_id,
            started_at,
            token.as_uuid(),
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run
            SET state = 'started', claim_token = $3, started_at = $4, deadline = $5
            WHERE action_id = $1 AND event_id = $2 AND state = 'pending'
            "#,
            key.action_id,
            key.event_id.as_uuid(),
            token.as_uuid(),
            started_at,
            deadline,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(ClaimedEventRun {
            run: AuthorizedEventRun {
                pending,
                access: run.access,
            },
            joined: Vec::new(),
            action,
            token,
            started_at,
            deadline,
        }))
    }

    async fn finalize(&self, run: FinalizeEventRun) -> Result<FinalizationResult, Report> {
        let mut tx = self.pool.begin().await?;
        // Bookkeeping retries wait for other bookkeeping, rather than reporting
        // a spurious stale token just because its action is locked.
        let action = sqlx::query!(
            "SELECT claim_token FROM scheduled_action WHERE id = $1 FOR UPDATE",
            run.key.action_id,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(action) = action else {
            // Drop only queues rollback. Release the action lock before returning
            // so an immediate SKIP LOCKED reconciliation can observe this action.
            tx.rollback().await?;
            return Ok(FinalizationResult::StaleClaim);
        };
        let stored = sqlx::query!(
            r#"
            SELECT state, claim_token FROM scheduled_action_event_run
            WHERE action_id = $1 AND event_id = $2 FOR UPDATE
            "#,
            run.key.action_id,
            run.key.event_id.as_uuid(),
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(stored) = stored else {
            tx.rollback().await?;
            return Ok(FinalizationResult::StaleClaim);
        };
        if stored.claim_token != Some(run.token.as_uuid()) {
            tx.rollback().await?;
            return Ok(FinalizationResult::StaleClaim);
        }
        if stored.state == "finished" {
            tx.rollback().await?;
            return Ok(FinalizationResult::AlreadyFinalized);
        }
        // Delayed bookkeeping may still finish its own claim. Reconciliation
        // uses the same lock: whichever terminal transition commits first wins.
        if stored.state != "started" || action.claim_token != stored.claim_token {
            tx.rollback().await?;
            return Ok(FinalizationResult::StaleClaim);
        }
        let mut execution_record_id = None;
        if let Some(record) = run.execution.record {
            if record.action_id != run.key.action_id {
                bail!("execution record belongs to another action");
            }
            // The run's id, known since its claim, when the executor gave one.
            let id = record.id.unwrap_or_else(generate_uuid_v7);
            execution_record_id = Some(sqlx::query_scalar!(
                r#"
                INSERT INTO action_execution_record
                    (id, action_id, resource_id, start_time, end_time, is_success, result, created_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                ON CONFLICT (id) DO NOTHING RETURNING id
                "#,
                id,
                run.key.action_id,
                record.resource_id,
                record.start_time,
                record.end_time,
                matches!(run.execution.outcome, EventRunOutcome::Succeeded),
                without_nul(record.result),
                record.created_at,
            )
            .fetch_one(&mut *tx)
            .await?);
        }
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run
            SET state = 'finished', finished_at = $3, outcome = $4, execution_record_id = $5,
                event_context = event_context #- '{github,payload}'
            WHERE action_id = $1 AND event_id = $2
            "#,
            run.key.action_id,
            run.key.event_id.as_uuid(),
            run.finished_at,
            serde_json::to_value(run.execution.outcome)?,
            execution_record_id,
        )
        .execute(&mut *tx)
        .await?;
        drop_joined_payloads(&mut tx, run.key.action_id, run.token.as_uuid()).await?;
        release_claim(&mut tx, run.key.action_id, run.token.as_uuid()).await?;
        tx.commit().await?;
        Ok(FinalizationResult::Finalized)
    }

    async fn cancel_pending(
        &self,
        key: EventRunKey,
        revision: ConfigurationRevision,
        reason: CancellationReason,
    ) -> Result<(), Report> {
        let mut tx = self.pool.begin().await?;
        sqlx::query_scalar!(
            "SELECT id FROM scheduled_action WHERE id = $1 FOR UPDATE",
            key.action_id,
        )
        .fetch_optional(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run SET state = 'finished', finished_at = now(), outcome = $4,
                event_context = event_context #- '{github,payload}'
            WHERE action_id = $1 AND event_id = $2 AND configuration_revision = $3 AND state = 'pending'
            "#,
            key.action_id,
            key.event_id.as_uuid(),
            revision.get(),
            serde_json::to_value(EventRunOutcome::Cancelled { reason })?,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn skip_pending(
        &self,
        key: EventRunKey,
        revision: ConfigurationRevision,
        reason: CancellationReason,
        record: ActionExecutionRecord,
    ) -> Result<(), Report> {
        if record.action_id != key.action_id {
            bail!("execution record belongs to another action");
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query_scalar!(
            "SELECT id FROM scheduled_action WHERE id = $1 FOR UPDATE",
            key.action_id,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let skipped = sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action_event_run SET state = 'finished', finished_at = now(), outcome = $4,
                event_context = event_context #- '{github,payload}'
            WHERE action_id = $1 AND event_id = $2 AND configuration_revision = $3 AND state = 'pending'
            RETURNING event_id
            "#,
            key.action_id,
            key.event_id.as_uuid(),
            revision.get(),
            serde_json::to_value(EventRunOutcome::Cancelled { reason })?,
        )
        .fetch_optional(&mut *tx)
        .await?;
        if skipped.is_none() {
            tx.rollback().await?;
            return Ok(());
        }
        // The dispatcher's id for the run, which its condition check's AI
        // was recorded under.
        let id = record.id.unwrap_or_else(generate_uuid_v7);
        sqlx::query!(
            r#"
            INSERT INTO action_execution_record
                (id, action_id, resource_id, start_time, end_time, is_success, result, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
            id,
            key.action_id,
            record.resource_id,
            record.start_time,
            record.end_time,
            record.is_success,
            without_nul(record.result),
            record.created_at,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run SET execution_record_id = $3
            WHERE action_id = $1 AND event_id = $2
            "#,
            key.action_id,
            key.event_id.as_uuid(),
            id,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn reconcile(&self, now: DateTime<Utc>, limit: PageSize) -> Result<u16, Report> {
        let candidates = sqlx::query!(
            r#"
            SELECT r.action_id, r.event_id FROM scheduled_action_event_run r
            JOIN scheduled_action a ON a.id = r.action_id
            WHERE (r.state = 'started' AND r.deadline <= $1)
               OR (r.state = 'pending' AND (NOT a.enabled OR a.block_reasons <> '{}'
                   OR a.event_filters IS NULL
                   OR a.configuration_revision <> r.configuration_revision))
            ORDER BY r.admission_order LIMIT $2 FOR UPDATE OF a SKIP LOCKED
            "#,
            now,
            i64::from(limit.get()),
        )
        .fetch_all(&self.pool)
        .await?;
        let mut affected = 0;
        for candidate in candidates {
            let mut tx = self.pool.begin().await?;
            if !lock_action(&mut tx, candidate.action_id).await? {
                continue;
            }
            // Recheck under the action lock. A cancellation cannot race past
            // start, and reconciliation never overwrites a completed outcome.
            let updated = sqlx::query!(
                r#"
                UPDATE scheduled_action_event_run r
                SET state = 'finished', finished_at = $3,
                    event_context = r.event_context #- '{github,payload}',
                    outcome = CASE WHEN r.state = 'started' THEN $4::jsonb
                        WHEN NOT a.enabled OR a.block_reasons <> '{}' THEN $5::jsonb
                        ELSE $6::jsonb END
                FROM scheduled_action a
                WHERE r.action_id = $1 AND r.event_id = $2 AND a.id = r.action_id
                  AND ((r.state = 'started' AND r.deadline <= $3)
                    OR (r.state = 'pending' AND (NOT a.enabled OR a.block_reasons <> '{}'
                        OR a.event_filters IS NULL
                        OR a.configuration_revision <> r.configuration_revision)))
                RETURNING r.claim_token
                "#,
                candidate.action_id,
                candidate.event_id,
                now,
                serde_json::to_value(EventRunOutcome::Interrupted)?,
                serde_json::to_value(EventRunOutcome::Cancelled {
                    reason: CancellationReason::Disabled
                })?,
                serde_json::to_value(EventRunOutcome::Cancelled {
                    reason: CancellationReason::Superseded
                })?,
            )
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(updated) = updated {
                if let Some(token) = updated.claim_token {
                    drop_joined_payloads(&mut tx, candidate.action_id, token).await?;
                    release_claim(&mut tx, candidate.action_id, token).await?;
                    close_run(&mut tx, token, now).await?;
                }
                affected += 1;
            }
            tx.commit().await?;
        }
        Ok(affected)
    }
}

/// Most events read for a trial, of one routine and in all.
const RECENT_EVENTS_OF_ROUTINE: i64 = 20;
const RECENT_EVENTS: i64 = 200;

impl RecentEvents for PgEventRunRepo {
    async fn recent_events(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> Result<Vec<EventReference>, Report> {
        // Event ids are UUIDv7: the key's order is the order they happened in.
        let rows = sqlx::query_as!(
            PendingRow,
            r#"
            SELECT run.action_id, run.event_id, run.configuration_revision, run.event_context,
                   run.condition_met, run.admitted_at AS retried_since, run.traceparent
            FROM scheduled_action AS routine
            CROSS JOIN LATERAL (
                SELECT action_id, event_id, configuration_revision, event_context, condition_met,
                       admitted_at, traceparent
                FROM scheduled_action_event_run
                WHERE action_id = routine.id
                ORDER BY event_id DESC
                LIMIT $2
            ) AS run
            WHERE routine.owner = $1 AND routine.event_filters IS NOT NULL
            ORDER BY run.event_id DESC
            LIMIT $3
            "#,
            owner.as_ref(),
            RECENT_EVENTS_OF_ROUTINE,
            RECENT_EVENTS,
        )
        .fetch_all(&self.pool)
        .await?;
        // A row of an event this build can't read is only left out.
        Ok(rows
            .into_iter()
            .filter_map(|row| PendingEventRun::try_from(row).ok())
            .map(|run| run.event)
            .collect())
    }
}

/// End `event`'s new pending run as dropped when its routine, whose row the
/// caller holds, already had as many as it takes. Whether it did.
async fn drop_past_queue(
    tx: &mut Transaction<'_, Postgres>,
    action_id: Uuid,
    event: EventId,
) -> Result<bool, Report> {
    let dropped = sqlx::query!(
        r#"
        UPDATE scheduled_action_event_run
        SET state = 'finished', finished_at = now(), outcome = $3,
            event_context = event_context #- '{github,payload}'
        WHERE action_id = $1 AND event_id = $2
          AND (SELECT count(*) FROM scheduled_action_event_run
               WHERE action_id = $1 AND state = 'pending') > $4
        "#,
        action_id,
        event.as_uuid(),
        serde_json::to_value(EventRunOutcome::Cancelled {
            reason: CancellationReason::QueueFull
        })?,
        i64::from(MAX_QUEUED_EVENTS),
    )
    .execute(&mut **tx)
    .await?;
    Ok(dropped.rows_affected() > 0)
}

/// Drop the payloads of the events run `token`, which is over, took along.
async fn drop_joined_payloads(
    tx: &mut Transaction<'_, Postgres>,
    action_id: Uuid,
    token: Uuid,
) -> Result<(), Report> {
    sqlx::query!(
        r#"
        UPDATE scheduled_action_event_run
        SET event_context = event_context #- '{github,payload}'
        WHERE action_id = $1 AND claim_token = $2 AND event_context #> '{github,payload}' IS NOT NULL
        "#,
        action_id,
        token,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Close the record of run `run`, which nobody will go on with: one that
/// waited for its owner ran out of time, any other died.
pub(crate) async fn close_run(
    tx: &mut Transaction<'_, Postgres>,
    run: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE scheduled_action_run
        SET status = CASE WHEN waiting_until IS NULL THEN 'cancelled' ELSE 'expired' END,
            finished_at = $2, waiting_until = NULL, waiting_state = NULL
        WHERE run_id = $1 AND finished_at IS NULL
        "#,
        run,
        now,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn release_claim(
    tx: &mut Transaction<'_, Postgres>,
    action_id: Uuid,
    token: Uuid,
) -> Result<(), Report> {
    sqlx::query!(
        r#"
        UPDATE scheduled_action SET claimed = NULL, claim_token = NULL, updated_at = now()
        WHERE id = $1 AND claim_token = $2
        "#,
        action_id,
        token,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The smallest UUIDv7 stamped at or after `at`: its millisecond timestamp,
/// the version and variant bits, and nothing else.
fn first_uuid_v7_at(at: DateTime<Utc>) -> Uuid {
    let millis = u128::try_from(at.timestamp_millis()).unwrap_or(0) & ((1 << 48) - 1);
    Uuid::from_u128((millis << 80) | (0x7 << 76) | (0b10 << 62))
}
