//! Smart Group CRUD and execution persistence for [`super::PgKbRepo`].

use chrono::Utc;
use saved_views_core::{View, ViewChanges, ViewRepository as _};
use saved_views_outbound::PgViewStorage;
use uuid::Uuid;

use super::PgKbRepo;
use super::search::execute_single_search_query;
use kb_core::models::{
    CreateKbSmartGroupCommand, DEFAULT_KB_LIMIT, KB_SMART_GROUP_KIND, KbError, KbSearchQuery,
    KbSmartGroup, KbSmartGroupConfig, KbSmartGroupRunResult, UpdateKbSmartGroupCommand,
};

fn build_count_query(config: &KbSmartGroupConfig) -> KbSearchQuery {
    KbSearchQuery {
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
        quotes: None,
        query_embedding: None,
    }
}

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

        let storage = PgViewStorage::new(self.pool.clone());
        let created = storage
            .create(&View {
                id,
                user_id: user_id.to_string(),
                name: cmd.name.clone(),
                config: config_json,
                appearance: None,
                created_at: now,
                updated_at: now,
                revision: 1,
                shared_team_id: cmd.shared_team_id,
            })
            .await
            .map_err(anyhow::Error::from)?
            .ok_or_else(|| KbError::Conflict("smart group id was deleted".into()))?;

        let count_res =
            execute_single_search_query(&self.pool, user_id, &build_count_query(&config)).await?;

        Ok(KbSmartGroup {
            id: created.id,
            name: created.name,
            user_id: created.user_id,
            shared_team_id: created.shared_team_id,
            revision: created.revision,
            config,
            match_count: count_res.total_count,
            created_at: created.created_at,
            updated_at: created.updated_at,
        })
    }

    pub(super) async fn update_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        cmd: &UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        let storage = PgViewStorage::new(self.pool.clone());
        let existing = storage
            .get(smart_group_id)
            .await
            .map_err(anyhow::Error::from)?
            .filter(|v| {
                v.user_id == user_id
                    && v.config.get("kind").and_then(|k| k.as_str()) == Some(KB_SMART_GROUP_KIND)
            })
            .ok_or(KbError::NotFound)?;

        if let Some(expected_rev) = cmd.revision
            && existing.revision != expected_rev
        {
            return Err(KbError::Conflict(format!(
                "smart group revision conflict: expected {expected_rev}, current {}",
                existing.revision
            )));
        }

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
        let updated = storage
            .update(
                smart_group_id,
                user_id,
                existing.revision,
                ViewChanges {
                    name: Some(&next_name),
                    config: Some(&config_json),
                    shared_team_id: existing.shared_team_id,
                },
            )
            .await
            .map_err(anyhow::Error::from)?
            .ok_or_else(|| {
                KbError::Conflict("smart group was modified concurrently; retry update".into())
            })?;

        let count_res =
            execute_single_search_query(&self.pool, user_id, &build_count_query(&config)).await?;

        Ok(KbSmartGroup {
            id: updated.id,
            name: updated.name,
            user_id: updated.user_id,
            shared_team_id: updated.shared_team_id,
            revision: updated.revision,
            config,
            match_count: count_res.total_count,
            created_at: updated.created_at,
            updated_at: updated.updated_at,
        })
    }

    pub(super) async fn delete_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
    ) -> Result<(), KbError> {
        let storage = PgViewStorage::new(self.pool.clone());
        let existing = storage
            .get(smart_group_id)
            .await
            .map_err(anyhow::Error::from)?
            .filter(|v| {
                v.user_id == user_id
                    && v.config.get("kind").and_then(|k| k.as_str()) == Some(KB_SMART_GROUP_KIND)
            })
            .ok_or(KbError::NotFound)?;

        delete_smart_group_at_revision(&storage, smart_group_id, user_id, existing.revision).await
    }
}

pub(super) async fn delete_smart_group_at_revision(
    storage: &PgViewStorage,
    smart_group_id: Uuid,
    user_id: &str,
    expected_revision: i64,
) -> Result<(), KbError> {
    let deleted = storage
        .delete(smart_group_id, user_id, expected_revision)
        .await
        .map_err(anyhow::Error::from)?;

    if !deleted {
        let still_exists = storage
            .get(smart_group_id)
            .await
            .map_err(anyhow::Error::from)?
            .is_some_and(|v| {
                v.user_id == user_id
                    && v.config.get("kind").and_then(|k| k.as_str()) == Some(KB_SMART_GROUP_KIND)
            });
        if still_exists {
            return Err(KbError::Conflict(
                "smart group was modified concurrently; retry delete".into(),
            ));
        }
        return Err(KbError::NotFound);
    }
    Ok(())
}

impl PgKbRepo {
    pub(super) async fn run_smart_group_impl(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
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
        let effective_limit = limit
            .filter(|l| *l > 0)
            .unwrap_or(config.limit)
            .clamp(1, 100);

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
                quotes: None,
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
