//! Smart Rules CRUD, manual execution, and automatic `on_import` / `on_tag` evaluation.

use chrono::{DateTime, Utc};
use entity_access_db_utils::{
    EntityType,
    project_grants::{drop_project_grants, inherit_project_grants, refuse_filing_in},
    team_share,
};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::PgKbRepo;
use super::access::{
    check_document_edit_tx, check_document_owner_tx, check_project_edit_tx, map_sqlx_error,
};
use super::replicants::add_replicant_tx;
use super::tags::{apply_tags_tx, fetch_document_tags_tx, fetch_tag_names_tx};
use kb_core::{
    classify::{SmartRuleEvalCandidate, record_matches_smart_rule_filter},
    models::{
        CreateKbSmartRuleCommand, InboxState, KbError, KbSmartRule, KbSmartRuleAction,
        KbSmartRuleRun, KbSmartRuleRunResult, KbSmartRuleTrigger, KbTriggeredSmartRules, TagScope,
        UpdateKbRecordTagsCommand, UpdateKbSmartRuleCommand, resolve_smart_rule_interval,
    },
};

#[derive(sqlx::FromRow)]
struct SmartRuleRow {
    id: Uuid,
    database_id: Uuid,
    name: String,
    enabled: bool,
    trigger_kind: String,
    schedule_interval_minutes: Option<i32>,
    next_run_at: Option<DateTime<Utc>>,
    last_run_at: Option<DateTime<Utc>>,
    filter_query: String,
    actions_json: serde_json::Value,
    created_by: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

/// Records a rule run reads and filters at a time.
const RULE_RUN_PAGE: usize = 200;

/// Matching records a rule run changes in one transaction. It is small because
/// the transaction holds the lock every change of sharing waits for.
const RULE_RUN_BATCH: usize = 25;

/// Records that may fail before a rule run gives up.
const RULE_RUN_MAX_FAILURES: usize = 20;

fn map_rule_row(row: SmartRuleRow) -> Result<KbSmartRule, KbError> {
    let trigger_kind = KbSmartRuleTrigger::parse(&row.trigger_kind)?;
    let actions: Vec<KbSmartRuleAction> = serde_json::from_value(row.actions_json)
        .map_err(|e| KbError::Internal(anyhow::anyhow!("invalid smart rule actions_json: {e}")))?;
    Ok(KbSmartRule {
        id: row.id,
        database_id: row.database_id,
        name: row.name,
        enabled: row.enabled,
        trigger_kind,
        schedule_interval_minutes: row.schedule_interval_minutes,
        next_run_at: row.next_run_at,
        last_run_at: row.last_run_at,
        filter_query: row.filter_query,
        actions,
        created_by: row.created_by,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

/// When an `enabled` rule with `interval` runs next, counted from `now`.
fn next_scheduled_run(
    enabled: bool,
    interval: Option<i32>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    interval
        .filter(|_| enabled)
        .map(|minutes| now + chrono::Duration::minutes(i64::from(minutes)))
}

#[derive(sqlx::FromRow)]
struct EvalRecordRow {
    id: String,
    project_id: Option<String>,
    name: String,
    file_type: String,
    inbox_state: String,
    extracted_text: String,
    source_url: Option<String>,
}

#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
async fn validate_rule_action_groups_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    database_id: Uuid,
    actions: &[KbSmartRuleAction],
) -> Result<(), KbError> {
    for action in actions {
        let (KbSmartRuleAction::ReplicateToGroup { group_id }
        | KbSmartRuleAction::MoveToGroup { group_id }) = action
        else {
            continue;
        };

        let meta: Option<(Uuid, bool)> = sqlx::query_as(
            r#"
            SELECT gm.kb_database_id, gm.is_inbox_group
            FROM kb_group_meta gm
            JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
            WHERE gm.project_id = $1
            "#,
        )
        .bind(group_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;

        let Some((group_db_id, is_inbox)) = meta else {
            return Err(KbError::NotFound);
        };
        if group_db_id != database_id {
            return Err(KbError::BadRequest(
                "smart rule target group must belong to the same KB database".into(),
            ));
        }
        if is_inbox {
            return Err(KbError::BadRequest(
                "smart rule target group cannot be an inbox group".into(),
            ));
        }
        if !check_project_edit_tx(tx, user_id, group_id).await? {
            return Err(KbError::NotFound);
        }
    }
    Ok(())
}

#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
async fn move_record_to_group_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    database_id: Uuid,
    current_project_id: Option<&str>,
    current_inbox_state: InboxState,
    dest_group_id: &str,
) -> Result<bool, KbError> {
    if current_project_id == Some(dest_group_id) && current_inbox_state == InboxState::Filed {
        return Ok(false);
    }
    if !check_document_owner_tx(tx, user_id, document_id).await? {
        return Ok(false);
    }
    if !check_project_edit_tx(tx, user_id, dest_group_id).await? {
        return Ok(false);
    }

    if current_project_id != Some(dest_group_id)
        && let Ok(doc_uuid) = rox_uuid::string_to_uuid(document_id)
    {
        refuse_filing_in(tx, &doc_uuid, EntityType::Document, Some(dest_group_id))
            .await
            .map_err(map_sqlx_error)?;

        if let Some(old_proj_uuid) =
            current_project_id.and_then(|s| rox_uuid::string_to_uuid(s).ok())
        {
            drop_project_grants(tx, &doc_uuid, EntityType::Document, &old_proj_uuid)
                .await
                .map_err(map_sqlx_error)?;
        }
        if let Ok(new_proj_uuid) = rox_uuid::string_to_uuid(dest_group_id) {
            inherit_project_grants(tx, &doc_uuid, EntityType::Document, &new_proj_uuid)
                .await
                .map_err(map_sqlx_error)?;
        }
    }

    sqlx::query(r#"UPDATE "Document" SET "projectId" = $2, "updatedAt" = NOW() WHERE id = $1"#)
        .bind(document_id)
        .bind(dest_group_id)
        .execute(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;

    sqlx::query(
        r#"
        UPDATE kb_record_meta
        SET inbox_state = 'filed', updated_at = NOW()
        WHERE document_id = $1
        "#,
    )
    .bind(document_id)
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    sqlx::query(
        r#"
        DELETE FROM kb_record_groups
        WHERE record_id = $1 AND is_primary = TRUE AND group_id <> $2
        "#,
    )
    .bind(document_id)
    .bind(dest_group_id)
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    sqlx::query(
        r#"
        INSERT INTO kb_record_groups (record_id, group_id, database_id, is_primary)
        VALUES ($1, $2, $3, TRUE)
        ON CONFLICT (record_id, group_id) DO UPDATE SET
            is_primary = TRUE,
            database_id = EXCLUDED.database_id
        "#,
    )
    .bind(document_id)
    .bind(dest_group_id)
    .bind(database_id)
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    Ok(true)
}

/// Those of `record_ids` that `user_id` may edit and `rule` matches, oldest first,
/// each with its tag names.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
async fn matching_records_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    rule: &KbSmartRule,
    record_ids: &[String],
) -> Result<Vec<(EvalRecordRow, Vec<String>)>, KbError> {
    let records = sqlx::query_as::<_, EvalRecordRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT
                d.id,
                d."projectId" AS project_id,
                d.name,
                COALESCE(d."fileType", 'txt') AS file_type,
                rm.inbox_state,
                rm.extracted_text,
                rm.source_url
            FROM kb_record_meta rm
            JOIN "Document" d ON d.id = rm.document_id AND d."deletedAt" IS NULL
            WHERE rm.kb_database_id = $2
              AND rm.document_id = ANY($3)
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document'
                        AND ea.entity_id::text = d.id
                        AND ea.access_level IN ('edit'::"AccessLevel", 'owner'::"AccessLevel")
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          EXISTS (
                              SELECT 1 FROM "Project" p
                              WHERE p.id = d."projectId" AND p."userId" = $1 AND p."deletedAt" IS NULL
                          )
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = d."projectId"
                                AND ea.access_level IN ('edit'::"AccessLevel", 'owner'::"AccessLevel")
                          )
                      )
                  )
              )
            ORDER BY rm.created_at ASC, d.id ASC
            "#,
        )
        .bind(user_id)
        .bind(rule.database_id)
        .bind(record_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;

    let mut tags = fetch_tag_names_tx(tx, user_id, record_ids).await?;
    let mut matching = Vec::new();
    for rec in records {
        let tag_names = tags.remove(&rec.id).unwrap_or_default();
        let candidate = SmartRuleEvalCandidate {
            name: &rec.name,
            file_type: &rec.file_type,
            inbox_state: InboxState::parse(&rec.inbox_state)?,
            extracted_text: &rec.extracted_text,
            source_url: rec.source_url.as_deref(),
            tag_names: &tag_names,
        };
        if record_matches_smart_rule_filter(&rule.filter_query, &candidate) {
            matching.push((rec, tag_names));
        }
    }
    Ok(matching)
}

async fn apply_rule_actions_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    database_id: Uuid,
    rec: &mut EvalRecordRow,
    tag_names: &mut Vec<String>,
    actions: &[KbSmartRuleAction],
) -> Result<bool, KbError> {
    let mut changed = false;
    for action in actions {
        match action {
            KbSmartRuleAction::AddTags { tags } => {
                let missing: Vec<String> = tags
                    .iter()
                    .filter(|wanted| {
                        let lower = wanted.trim().to_lowercase();
                        !lower.is_empty() && !tag_names.iter().any(|t| t.to_lowercase() == lower)
                    })
                    .cloned()
                    .collect();
                if !missing.is_empty() {
                    let updated_tags = apply_tags_tx(
                        tx,
                        user_id,
                        &rec.id,
                        &UpdateKbRecordTagsCommand {
                            add: missing,
                            remove: vec![],
                            set_option_ids: None,
                            scope: Some(TagScope::User),
                        },
                    )
                    .await?;
                    *tag_names = updated_tags.into_iter().map(|t| t.name).collect();
                    changed = true;
                }
            }
            KbSmartRuleAction::ReplicateToGroup { group_id } => {
                if add_replicant_tx(tx, user_id, &rec.id, group_id).await? {
                    changed = true;
                }
            }
            KbSmartRuleAction::MoveToGroup { group_id } => {
                let current_state = InboxState::parse(&rec.inbox_state)?;
                if move_record_to_group_tx(
                    tx,
                    user_id,
                    &rec.id,
                    database_id,
                    rec.project_id.as_deref(),
                    current_state,
                    group_id,
                )
                .await?
                {
                    rec.project_id = Some(group_id.clone());
                    rec.inbox_state = InboxState::Filed.as_str().to_string();
                    changed = true;
                }
            }
            // The service starts routines once per rule run, not once per record.
            KbSmartRuleAction::RunRoutine { .. } => {}
        }
    }
    Ok(changed)
}

impl PgKbRepo {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn list_smart_rules_impl(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<Vec<KbSmartRule>, KbError> {
        let can_view: bool = sqlx::query_scalar(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT EXISTS (
                SELECT 1
                FROM kb_databases kb
                JOIN "Project" p ON p.id = kb.root_project_id AND p."deletedAt" IS NULL
                WHERE kb.id = $2
                  AND kb.deleted_at IS NULL
                  AND (
                      p."userId" = $1
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'project'
                            AND ea.entity_id::text = kb.root_project_id
                      )
                  )
            )
            "#,
        )
        .bind(user_id)
        .bind(database_id)
        .fetch_one(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        if !can_view {
            return Err(KbError::NotFound);
        }

        let rows = sqlx::query_as::<_, SmartRuleRow>(
            r#"
            SELECT id, database_id, name, enabled, trigger_kind, schedule_interval_minutes, next_run_at, last_run_at, filter_query, actions_json, created_by, created_at, updated_at
            FROM kb_smart_rules
            WHERE database_id = $1
            ORDER BY created_at ASC, id ASC
            "#,
        )
        .bind(database_id)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        rows.into_iter().map(map_rule_row).collect()
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn create_smart_rule_impl(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;

        let root_project_id: String = sqlx::query_scalar(
            r#"SELECT root_project_id FROM kb_databases WHERE id = $1 AND deleted_at IS NULL"#,
        )
        .bind(cmd.database_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        if !check_project_edit_tx(&mut tx, user_id, &root_project_id).await? {
            return Err(KbError::NotFound);
        }

        validate_rule_action_groups_tx(&mut tx, user_id, cmd.database_id, &cmd.actions).await?;

        let rule_id = Uuid::now_v7();
        let now = Utc::now();
        let next_run_at = next_scheduled_run(cmd.enabled, cmd.schedule_interval_minutes, now);
        let actions_json = serde_json::to_value(&cmd.actions)
            .map_err(|e| KbError::Internal(anyhow::anyhow!(e)))?;

        sqlx::query(
            r#"
            INSERT INTO kb_smart_rules (
                id, database_id, name, enabled, trigger_kind, schedule_interval_minutes, next_run_at,
                filter_query, actions_json, created_by, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)
            "#,
        )
        .bind(rule_id)
        .bind(cmd.database_id)
        .bind(&cmd.name)
        .bind(cmd.enabled)
        .bind(cmd.trigger_kind.as_str())
        .bind(cmd.schedule_interval_minutes)
        .bind(next_run_at)
        .bind(&cmd.filter_query)
        .bind(&actions_json)
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;

        Ok(KbSmartRule {
            id: rule_id,
            database_id: cmd.database_id,
            name: cmd.name.clone(),
            enabled: cmd.enabled,
            trigger_kind: cmd.trigger_kind,
            schedule_interval_minutes: cmd.schedule_interval_minutes,
            next_run_at,
            last_run_at: None,
            filter_query: cmd.filter_query.clone(),
            actions: cmd.actions.clone(),
            created_by: user_id.to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn update_smart_rule_impl(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: &UpdateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;

        let existing = sqlx::query_as::<_, SmartRuleRow>(
            r#"
            SELECT r.id, r.database_id, r.name, r.enabled, r.trigger_kind, r.schedule_interval_minutes, r.next_run_at, r.last_run_at, r.filter_query, r.actions_json, r.created_by, r.created_at, r.updated_at
            FROM kb_smart_rules r
            JOIN kb_databases kb ON kb.id = r.database_id AND kb.deleted_at IS NULL
            WHERE r.id = $1
            FOR UPDATE OF r
            "#,
        )
        .bind(rule_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let root_project_id: String =
            sqlx::query_scalar(r#"SELECT root_project_id FROM kb_databases WHERE id = $1"#)
                .bind(existing.database_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;

        if !check_project_edit_tx(&mut tx, user_id, &root_project_id).await? {
            return Err(KbError::NotFound);
        }

        let existing_enabled = existing.enabled;
        let mut rule = map_rule_row(existing)?;
        let before = rule.clone();
        if let Some(name) = &cmd.name {
            rule.name = name.clone();
        }
        if let Some(enabled) = cmd.enabled {
            rule.enabled = enabled;
        }
        if let Some(trigger_kind) = cmd.trigger_kind {
            rule.trigger_kind = trigger_kind;
        }
        let interval = resolve_smart_rule_interval(
            rule.trigger_kind,
            cmd.schedule_interval_minutes,
            rule.schedule_interval_minutes,
        )?;
        let schedule_changed = interval != rule.schedule_interval_minutes
            || cmd
                .enabled
                .is_some_and(|enabled| enabled != existing_enabled);
        rule.schedule_interval_minutes = interval;
        if let Some(filter_query) = &cmd.filter_query {
            rule.filter_query = filter_query.clone();
        }
        if let Some(actions) = &cmd.actions {
            validate_rule_action_groups_tx(&mut tx, user_id, rule.database_id, actions).await?;
            rule.actions = actions.clone();
        }
        if user_id != rule.created_by && before.redirects_creator_access(&rule) {
            return Err(KbError::Unauthorized);
        }

        let now = Utc::now();
        // A changed interval or a re-enabled rule counts a full interval from now;
        // otherwise the rule keeps the run it already has due.
        if schedule_changed || rule.next_run_at.is_none() {
            rule.next_run_at = next_scheduled_run(rule.enabled, interval, now);
        }
        if interval.is_none() || !rule.enabled {
            rule.next_run_at = None;
        }
        let actions_json = serde_json::to_value(&rule.actions)
            .map_err(|e| KbError::Internal(anyhow::anyhow!(e)))?;

        sqlx::query(
            r#"
            UPDATE kb_smart_rules
            SET name = $2,
                enabled = $3,
                trigger_kind = $4,
                schedule_interval_minutes = $5,
                next_run_at = $6,
                filter_query = $7,
                actions_json = $8,
                updated_at = $9
            WHERE id = $1
            "#,
        )
        .bind(rule_id)
        .bind(&rule.name)
        .bind(rule.enabled)
        .bind(rule.trigger_kind.as_str())
        .bind(rule.schedule_interval_minutes)
        .bind(rule.next_run_at)
        .bind(&rule.filter_query)
        .bind(&actions_json)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;
        rule.updated_at = now;
        Ok(rule)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn delete_smart_rule_impl(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<(), KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;

        let root_project_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT kb.root_project_id
            FROM kb_smart_rules r
            JOIN kb_databases kb ON kb.id = r.database_id AND kb.deleted_at IS NULL
            WHERE r.id = $1
            "#,
        )
        .bind(rule_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        let Some(root_project_id) = root_project_id else {
            return Err(KbError::NotFound);
        };
        if !check_project_edit_tx(&mut tx, user_id, &root_project_id).await? {
            return Err(KbError::NotFound);
        }

        let res = sqlx::query(r#"DELETE FROM kb_smart_rules WHERE id = $1"#)
            .bind(rule_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        if res.rows_affected() == 0 {
            return Err(KbError::NotFound);
        }

        tx.commit().await.map_err(anyhow::Error::from)?;
        Ok(())
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn can_edit_database_impl(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<bool, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let root_project_id: Option<String> = sqlx::query_scalar(
            r#"SELECT root_project_id FROM kb_databases WHERE id = $1 AND deleted_at IS NULL"#,
        )
        .bind(database_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;
        match root_project_id {
            Some(root) => check_project_edit_tx(&mut tx, user_id, &root).await,
            None => Ok(false),
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn claim_due_scheduled_smart_rules_impl(
        &self,
        limit: i64,
    ) -> Result<Vec<(Uuid, String)>, KbError> {
        // `SKIP LOCKED` plus moving `next_run_at` a full interval ahead in the same
        // statement lets every replica poll without two of them running one rule.
        let claimed: Vec<(Uuid, String)> = sqlx::query_as(
            r#"
            UPDATE kb_smart_rules r
            SET next_run_at = NOW() + make_interval(mins => r.schedule_interval_minutes),
                last_run_at = NOW()
            FROM (
                SELECT due.id
                FROM kb_smart_rules due
                JOIN kb_databases kb ON kb.id = due.database_id AND kb.deleted_at IS NULL
                WHERE due.enabled = TRUE
                  AND due.trigger_kind = 'scheduled'
                  AND due.next_run_at <= NOW()
                ORDER BY due.next_run_at ASC
                LIMIT $1
                FOR UPDATE OF due SKIP LOCKED
            ) picked
            WHERE r.id = picked.id
            RETURNING r.id, r.created_by
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(claimed)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn evaluate_triggered_smart_rules_impl(
        &self,
        user_id: &str,
        document_id: &str,
        trigger: KbSmartRuleTrigger,
    ) -> Result<KbTriggeredSmartRules, KbError> {
        let rule_rows = sqlx::query_as::<_, SmartRuleRow>(
            r#"
            SELECT r.id, r.database_id, r.name, r.enabled, r.trigger_kind, r.schedule_interval_minutes, r.next_run_at, r.last_run_at, r.filter_query, r.actions_json, r.created_by, r.created_at, r.updated_at
            FROM kb_smart_rules r
            JOIN kb_record_meta rm ON rm.kb_database_id = r.database_id
            WHERE rm.document_id = $1
              AND r.enabled = TRUE
              AND r.trigger_kind = $2
            ORDER BY r.created_at ASC, r.id ASC
            "#,
        )
        .bind(document_id)
        .bind(trigger.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        if rule_rows.is_empty() {
            return Ok(KbTriggeredSmartRules::default());
        }

        let mut rules = Vec::with_capacity(rule_rows.len());
        for row in rule_rows {
            rules.push(map_rule_row(row)?);
        }

        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        if !check_document_edit_tx(&mut tx, user_id, document_id).await? {
            return Ok(KbTriggeredSmartRules::default());
        }

        let Some(mut rec) = sqlx::query_as::<_, EvalRecordRow>(
            r#"
            SELECT
                d.id,
                d."projectId" AS project_id,
                d.name,
                COALESCE(d."fileType", 'txt') AS file_type,
                rm.inbox_state,
                rm.extracted_text,
                rm.source_url
            FROM "Document" d
            JOIN kb_record_meta rm ON rm.document_id = d.id
            WHERE d.id = $1 AND d."deletedAt" IS NULL
            "#,
        )
        .bind(document_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        else {
            return Ok(KbTriggeredSmartRules::default());
        };

        let mut tag_names: Vec<String> = fetch_document_tags_tx(&mut tx, user_id, document_id)
            .await?
            .into_iter()
            .map(|t| t.name)
            .collect();

        let mut outcome = KbTriggeredSmartRules::default();
        for rule in rules {
            let inbox_state = InboxState::parse(&rec.inbox_state)?;
            let matches = {
                let candidate = SmartRuleEvalCandidate {
                    name: &rec.name,
                    file_type: &rec.file_type,
                    inbox_state,
                    extracted_text: &rec.extracted_text,
                    source_url: rec.source_url.as_deref(),
                    tag_names: &tag_names,
                };
                record_matches_smart_rule_filter(&rule.filter_query, &candidate)
            };
            if !matches {
                continue;
            }
            if apply_rule_actions_tx(
                &mut tx,
                user_id,
                rule.database_id,
                &mut rec,
                &mut tag_names,
                &rule.actions,
            )
            .await?
            {
                outcome.modified = true;
            }
            outcome.matched_rules.push(rule);
        }

        if outcome.modified {
            tx.commit().await.map_err(anyhow::Error::from)?;
        }
        Ok(outcome)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn run_smart_rule_impl(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<KbSmartRuleRun, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        let rule_row = sqlx::query_as::<_, SmartRuleRow>(
            r#"
            SELECT r.id, r.database_id, r.name, r.enabled, r.trigger_kind, r.schedule_interval_minutes, r.next_run_at, r.last_run_at, r.filter_query, r.actions_json, r.created_by, r.created_at, r.updated_at
            FROM kb_smart_rules r
            JOIN kb_databases kb ON kb.id = r.database_id AND kb.deleted_at IS NULL
            WHERE r.id = $1
            "#,
        )
        .bind(rule_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let root_project_id: String =
            sqlx::query_scalar(r#"SELECT root_project_id FROM kb_databases WHERE id = $1"#)
                .bind(rule_row.database_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;

        if !check_project_edit_tx(&mut tx, user_id, &root_project_id).await? {
            return Err(KbError::NotFound);
        }

        let rule = map_rule_row(rule_row)?;

        let record_ids = sqlx::query_scalar!(
            "SELECT document_id FROM kb_record_meta WHERE kb_database_id = $1 ORDER BY created_at, document_id",
            rule.database_id,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;
        tx.commit().await.map_err(anyhow::Error::from)?;

        let mut run = KbSmartRuleRunResult {
            rule,
            matched_count: 0,
            modified_record_ids: Vec::new(),
            started_routine_ids: Vec::new(),
            failed_routine_ids: Vec::new(),
        };
        let error = match self
            .run_rule_over(user_id, &root_project_id, &record_ids, &mut run)
            .await
        {
            Ok(true) => None,
            Ok(false) => return Err(KbError::NotFound),
            Err(error) => Some(error),
        };
        Ok(KbSmartRuleRun { result: run, error })
    }

    /// Apply the rule to every record it matches and add the outcome to `run`,
    /// which keeps what was done when this fails. `false` means the rule or the
    /// caller's access changed meanwhile.
    async fn run_rule_over(
        &self,
        user_id: &str,
        root_project_id: &str,
        record_ids: &[String],
        run: &mut KbSmartRuleRunResult,
    ) -> Result<bool, KbError> {
        // One record that fails must not keep the others from the rule.
        let mut failures = 0;
        let mut first_error = None;
        for page in record_ids.chunks(RULE_RUN_PAGE) {
            let matching = self.matching_record_ids(user_id, &run.rule, page).await?;
            let mut batches: Vec<&[String]> = matching.chunks(RULE_RUN_BATCH).rev().collect();
            while let Some(batch) = batches.pop() {
                match self
                    .apply_smart_rule_batch(user_id, root_project_id, batch, run)
                    .await
                {
                    Ok(true) => {}
                    Ok(false) => return Ok(false),
                    Err(_) if batch.len() > 1 => batches.extend(batch.chunks(1).rev()),
                    Err(error) => {
                        tracing::warn!(rule_id = %run.rule.id, record_id = ?batch.first(), error = ?error, "kb smart rule failed on a record");
                        failures += 1;
                        if failures == RULE_RUN_MAX_FAILURES {
                            return Err(error);
                        }
                        first_error.get_or_insert(error);
                    }
                }
            }
        }
        first_error.map_or(Ok(true), Err)
    }

    /// The records of `page` the rule matches, read without holding any lock.
    #[tracing::instrument(name = "kb.smart_rule.match_page", skip_all, err, fields(rule_id = %rule.id, records = page.len(), matched = tracing::field::Empty))]
    async fn matching_record_ids(
        &self,
        user_id: &str,
        rule: &KbSmartRule,
        page: &[String],
    ) -> Result<Vec<String>, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let matching = matching_records_tx(&mut tx, user_id, rule, page).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;
        tracing::Span::current().record("matched", matching.len());
        Ok(matching.into_iter().map(|(record, _)| record.id).collect())
    }

    /// Apply the rule to `batch` in one transaction and add the outcome to `run`.
    ///
    /// Access, the rule and each match are read again under the lock, because the
    /// batches before this one took time. `false` means the rule or the caller's
    /// access changed, and nothing was done.
    #[tracing::instrument(name = "kb.smart_rule.apply_batch", skip_all, err, fields(rule_id = %run.rule.id, records = batch.len(), matched = tracing::field::Empty, modified = tracing::field::Empty))]
    pub(super) async fn apply_smart_rule_batch(
        &self,
        user_id: &str,
        root_project_id: &str,
        batch: &[String],
        run: &mut KbSmartRuleRunResult,
    ) -> Result<bool, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;
        let unchanged = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM kb_smart_rules r
                JOIN kb_databases kb ON kb.id = r.database_id AND kb.deleted_at IS NULL
                WHERE r.id = $1 AND r.updated_at = $2
            ) AS "unchanged!"
            "#,
            run.rule.id,
            run.rule.updated_at,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;
        if !unchanged || !check_project_edit_tx(&mut tx, user_id, root_project_id).await? {
            return Ok(false);
        }

        let mut matched = 0_i64;
        let mut modified = Vec::new();
        for (mut rec, mut tag_names) in
            matching_records_tx(&mut tx, user_id, &run.rule, batch).await?
        {
            matched += 1;
            if apply_rule_actions_tx(
                &mut tx,
                user_id,
                run.rule.database_id,
                &mut rec,
                &mut tag_names,
                &run.rule.actions,
            )
            .await?
            {
                modified.push(rec.id);
            }
        }
        tx.commit().await.map_err(anyhow::Error::from)?;

        let span = tracing::Span::current();
        span.record("matched", matched);
        span.record("modified", modified.len());
        run.matched_count += matched;
        run.modified_record_ids.append(&mut modified);
        Ok(true)
    }
}
