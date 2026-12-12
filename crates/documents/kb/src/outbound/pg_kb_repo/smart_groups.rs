//! Smart Group CRUD and execution persistence for [`super::PgKbRepo`].

use chrono::Utc;
use uuid::Uuid;

use super::PgKbRepo;
use super::search::execute_single_search_query;
use crate::domain::models::{
    CreateKbSmartGroupCommand, DEFAULT_KB_LIMIT, KB_SMART_GROUP_KIND, KbError, KbSearchQuery,
    KbSmartGroup, KbSmartGroupConfig, KbSmartGroupRunResult, UpdateKbSmartGroupCommand,
};

impl PgKbRepo {
    pub(super) async fn create_smart_group_impl(
        &self,
        user_id: &str,
        cmd: &CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        if let Some(team_id) = cmd.shared_team_id {
            let is_member = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM team_user WHERE user_id = $1 AND team_id = $2) AS "ok!""#,
                user_id,
                team_id
            )
            .fetch_one(&self.pool)
            .await
            .map_err(anyhow::Error::from)?;
            if !is_member {
                return Err(KbError::Unauthorized);
            }
        }

        let id = Uuid::now_v7();
        let config = KbSmartGroupConfig {
            kind: KB_SMART_GROUP_KIND.to_string(),
            version: 1,
            predicate: cmd.predicate.clone(),
            sort: cmd.sort,
            sort_direction: cmd.sort_direction,
            limit: cmd.limit.unwrap_or(DEFAULT_KB_LIMIT).clamp(1, 100),
        };
        let config_json = serde_json::to_value(&config).map_err(anyhow::Error::from)?;
        let now = Utc::now();

        sqlx::query!(
            r#"
            INSERT INTO saved_view (id, user_id, name, config, created_at, updated_at, revision, shared_team_id)
            VALUES ($1, $2, $3, $4, $5, $5, 1, $6)
            "#,
            id,
            user_id,
            &cmd.name,
            config_json,
            now,
            cmd.shared_team_id
        )
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let count_query = KbSearchQuery {
            query: config.predicate.query.clone(),
            database_id: config.predicate.database_id,
            group_id: config.predicate.group_id.clone(),
            inbox_state: config.predicate.inbox_state,
            file_types: config.predicate.file_types.clone(),
            tag_names: config.predicate.tag_names.clone(),
            tag_option_ids: config.predicate.tag_option_ids.clone(),
            sort: Some(config.sort),
            sort_direction: Some(config.sort_direction),
            limit: Some(1),
            cursor: None,
            query_embedding: None,
        };
        let count_res = execute_single_search_query(&self.pool, user_id, &count_query).await?;

        Ok(KbSmartGroup {
            id,
            name: cmd.name.clone(),
            user_id: user_id.to_string(),
            shared_team_id: cmd.shared_team_id,
            revision: 1,
            config,
            match_count: count_res.total_count,
            created_at: now,
            updated_at: now,
        })
    }

    pub(super) async fn update_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: &UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        let existing = sqlx::query!(
            r#"
            SELECT id, user_id, name, config, shared_team_id, revision, created_at, updated_at
            FROM saved_view
            WHERE id = $1
              AND user_id = $2
              AND config->>'kind' = $3
            "#,
            smart_group_id,
            user_id,
            KB_SMART_GROUP_KIND
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let mut config: KbSmartGroupConfig =
            serde_json::from_value(existing.config).unwrap_or_default();
        if let Some(pred) = &cmd.predicate {
            config.predicate = pred.clone();
        }
        if let Some(sort) = cmd.sort {
            config.sort = sort;
        }
        if let Some(dir) = cmd.sort_direction {
            config.sort_direction = dir;
        }
        if let Some(limit) = cmd.limit {
            config.limit = limit.clamp(1, 100);
        }

        let next_name = cmd.name.clone().unwrap_or(existing.name);
        let config_json = serde_json::to_value(&config).map_err(anyhow::Error::from)?;
        let updated = sqlx::query!(
            r#"
            UPDATE saved_view
            SET name = $3,
                config = $4,
                updated_at = NOW(),
                revision = revision + 1
            WHERE id = $1 AND user_id = $2
            RETURNING revision, updated_at
            "#,
            smart_group_id,
            user_id,
            &next_name,
            config_json
        )
        .fetch_one(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let count_res = execute_single_search_query(
            &self.pool,
            user_id,
            &KbSearchQuery {
                query: config.predicate.query.clone(),
                database_id: config.predicate.database_id,
                group_id: config.predicate.group_id.clone(),
                inbox_state: config.predicate.inbox_state,
                file_types: config.predicate.file_types.clone(),
                tag_names: config.predicate.tag_names.clone(),
                tag_option_ids: config.predicate.tag_option_ids.clone(),
                sort: Some(config.sort),
                sort_direction: Some(config.sort_direction),
                limit: Some(1),
                cursor: None,
                query_embedding: None,
            },
        )
        .await?;

        Ok(KbSmartGroup {
            id: existing.id,
            name: next_name,
            user_id: existing.user_id,
            shared_team_id: existing.shared_team_id,
            revision: updated.revision,
            config,
            match_count: count_res.total_count,
            created_at: existing.created_at,
            updated_at: updated.updated_at,
        })
    }

    pub(super) async fn delete_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
    ) -> Result<(), KbError> {
        let deleted = sqlx::query!(
            r#"
            DELETE FROM saved_view
            WHERE id = $1
              AND user_id = $2
              AND config->>'kind' = $3
            "#,
            smart_group_id,
            user_id,
            KB_SMART_GROUP_KIND
        )
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        if deleted.rows_affected() == 0 {
            return Err(KbError::NotFound);
        }
        Ok(())
    }

    pub(super) async fn run_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: i64,
        cursor: Option<&str>,
    ) -> Result<KbSmartGroupRunResult, KbError> {
        let row = sqlx::query!(
            r#"
            SELECT sv.id, sv.name, sv.user_id, sv.shared_team_id, sv.revision, sv.config, sv.created_at, sv.updated_at
            FROM saved_view sv
            WHERE sv.id = $1
              AND sv.config->>'kind' = $3
              AND (
                  sv.user_id = $2
                  OR (sv.shared_team_id IS NOT NULL AND sv.shared_team_id IN (SELECT team_id FROM team_user WHERE user_id = $2))
              )
            "#,
            smart_group_id,
            user_id,
            KB_SMART_GROUP_KIND
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let config: KbSmartGroupConfig = serde_json::from_value(row.config).unwrap_or_default();
        let effective_limit = if limit > 0 { limit } else { config.limit }.clamp(1, 100);

        let search_res = execute_single_search_query(
            &self.pool,
            user_id,
            &KbSearchQuery {
                query: config.predicate.query.clone(),
                database_id: config.predicate.database_id,
                group_id: config.predicate.group_id.clone(),
                inbox_state: config.predicate.inbox_state,
                file_types: config.predicate.file_types.clone(),
                tag_names: config.predicate.tag_names.clone(),
                tag_option_ids: config.predicate.tag_option_ids.clone(),
                sort: Some(config.sort),
                sort_direction: Some(config.sort_direction),
                limit: Some(effective_limit),
                cursor: cursor.map(str::to_string),
                query_embedding: None,
            },
        )
        .await?;

        Ok(KbSmartGroupRunResult {
            smart_group: KbSmartGroup {
                id: row.id,
                name: row.name,
                user_id: row.user_id,
                shared_team_id: row.shared_team_id,
                revision: row.revision,
                config,
                match_count: search_res.total_count,
                created_at: row.created_at,
                updated_at: row.updated_at,
            },
            items: search_res.items,
            total_count: search_res.total_count,
            next_cursor: search_res.next_cursor,
        })
    }
}
