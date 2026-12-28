//! Database, Universal Inbox bootstrap, and Group persistence for [`super::PgKbRepo`].

use chrono::Utc;
use entity_access_db_utils::{
    AccessLevel, EntityAccessSourceType, EntityType, insert_entity_access_row,
    project_grants::{inherit_project_grants, refuse_filing},
    team_share,
};
use uuid::Uuid;

use super::PgKbRepo;
use super::access::{check_project_edit_tx, ensure_default_inbox_tx, map_sqlx_error};
use super::search::execute_single_search_query;
use kb_core::models::{
    CreateKbDatabaseCommand, CreateKbGroupCommand, KB_SMART_GROUP_KIND, KbBootstrapResponse,
    KbDatabase, KbError, KbGroup, KbSearchQuery, KbSmartGroup, KbSmartGroupConfig,
};

#[derive(sqlx::FromRow)]
struct DbGroupRow {
    project_id: String,
    kb_database_id: Uuid,
    parent_project_id: Option<String>,
    name: String,
    is_inbox_group: bool,
    icon: Option<String>,
    created_at: chrono::DateTime<Utc>,
    updated_at: chrono::DateTime<Utc>,
    record_count: i64,
}

impl PgKbRepo {
    pub(super) async fn ensure_default_inbox_impl(
        &self,
        user_id: &str,
    ) -> Result<Option<KbDatabase>, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let (inbox, created) = ensure_default_inbox_tx(&mut tx, user_id).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;
        Ok(created.then_some(inbox))
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn bootstrap_impl(
        &self,
        user_id: &str,
    ) -> Result<KbBootstrapResponse, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let (default_db, _) = ensure_default_inbox_tx(&mut tx, user_id).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;

        let db_rows = sqlx::query!(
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
                kb.id,
                kb.user_id,
                kb.team_id,
                kb.root_project_id,
                kb.name,
                kb.description,
                kb.is_default_inbox,
                kb.created_at,
                kb.updated_at
            FROM kb_databases kb
            JOIN "Project" p ON p.id = kb.root_project_id AND p."deletedAt" IS NULL
            WHERE kb.deleted_at IS NULL
              AND (
                  p."userId" = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'project'
                        AND ea.entity_id::text = kb.root_project_id
                  )
              )
            ORDER BY kb.is_default_inbox DESC, kb.created_at ASC
            "#,
            user_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let databases: Vec<KbDatabase> = db_rows
            .into_iter()
            .map(|r| KbDatabase {
                id: r.id,
                user_id: r.user_id,
                team_id: r.team_id,
                root_project_id: r.root_project_id,
                name: r.name,
                description: r.description,
                is_default_inbox: r.is_default_inbox,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();

        let db_ids: Vec<Uuid> = databases.iter().map(|d| d.id).collect();
        let group_rows: Vec<DbGroupRow> = if db_ids.is_empty() {
            Vec::new()
        } else {
            sqlx::query_as::<_, DbGroupRow>(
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
                    gm.project_id,
                    gm.kb_database_id,
                    p."parentId" AS parent_project_id,
                    p.name,
                    gm.is_inbox_group,
                    gm.icon,
                    gm.created_at,
                    gm.updated_at,
                    (
                        SELECT COUNT(DISTINCT d.id)
                        FROM "Document" d
                        JOIN kb_record_meta rm ON rm.document_id = d.id
                        WHERE d."deletedAt" IS NULL
                          AND (
                              (
                                  d."projectId" = gm.project_id
                                  AND (
                                      (gm.is_inbox_group AND rm.inbox_state = 'inbox')
                                      OR (NOT gm.is_inbox_group AND rm.inbox_state = 'filed')
                                  )
                              )
                              OR (
                                  NOT gm.is_inbox_group
                                  AND EXISTS (
                                      SELECT 1
                                      FROM kb_record_groups rg
                                      WHERE rg.record_id = d.id
                                        AND rg.group_id = gm.project_id
                                  )
                              )
                          )
                          AND (
                              d.owner = $1
                              OR p."userId" = $1
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                              )
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project' AND ea.entity_id::text = gm.project_id
                              )
                          )
                    ) AS record_count
                FROM kb_group_meta gm
                JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
                WHERE gm.kb_database_id = ANY($2)
                  AND (
                      p."userId" = $1
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'project' AND ea.entity_id::text = gm.project_id
                      )
                  )
                ORDER BY gm.is_inbox_group DESC, p.name ASC
                "#,
            )
            .bind(user_id)
            .bind(&db_ids)
            .fetch_all(&self.pool)
            .await
            .map_err(anyhow::Error::from)?
        };

        let groups: Vec<KbGroup> = group_rows
            .into_iter()
            .map(|r| KbGroup {
                project_id: r.project_id,
                kb_database_id: r.kb_database_id,
                parent_project_id: r.parent_project_id,
                name: r.name,
                is_inbox_group: r.is_inbox_group,
                icon: r.icon,
                record_count: r.record_count,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();

        let inbox_count = sqlx::query_scalar!(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT COUNT(*) AS "cnt!"
            FROM kb_record_meta rm
            JOIN "Document" d ON d.id = rm.document_id
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE d."deletedAt" IS NULL
              AND rm.inbox_state = 'inbox'
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document'
                        AND ea.entity_id::text = d.id
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          (p.id IS NOT NULL AND p."userId" = $1)
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = d."projectId"
                          )
                      )
                  )
              )
            "#,
            user_id
        )
        .fetch_one(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let sg_rows = sqlx::query!(
            r#"
            SELECT
                sv.id,
                sv.name,
                sv.user_id,
                sv.shared_team_id,
                sv.revision,
                sv.config,
                sv.created_at,
                sv.updated_at
            FROM saved_view sv
            LEFT JOIN saved_view_position svp
              ON svp.saved_view_id = sv.id AND svp.user_id = $1
            WHERE sv.config->>'kind' = $2
              AND (
                  sv.user_id = $1
                  OR (sv.shared_team_id IS NOT NULL AND sv.shared_team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
              )
            ORDER BY COALESCE(svp.position, 2147483647) ASC, sv.created_at ASC
            "#,
            user_id,
            KB_SMART_GROUP_KIND
        )
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let mut smart_groups = Vec::with_capacity(sg_rows.len());
        let mut join_set = tokio::task::JoinSet::new();
        let mut results_by_idx: Vec<Option<KbSmartGroup>> = vec![None; sg_rows.len()];

        for (idx, r) in sg_rows.into_iter().enumerate() {
            let id = r.id;
            let name = r.name;
            let row_user_id = r.user_id;
            let shared_team_id = r.shared_team_id;
            let revision = r.revision;
            let created_at = r.created_at;
            let updated_at = r.updated_at;
            let config: KbSmartGroupConfig = serde_json::from_value(r.config).unwrap_or_default();
            let pool = self.pool.clone();
            let uid = user_id.to_string();
            let pred = config.predicate.clone();
            let sort = config.sort;
            let sort_direction = config.sort_direction;
            join_set.spawn(async move {
                let count_query = KbSearchQuery {
                    query: pred.query,
                    database_id: pred.database_id,
                    group_id: pred.group_id,
                    inbox_state: pred.inbox_state,
                    file_types: pred.file_types,
                    tag_names: pred.tag_names,
                    tag_option_ids: pred.tag_option_ids,
                    sort: Some(sort),
                    sort_direction: Some(sort_direction),
                    limit: Some(1),
                    cursor: None,
                    quotes: None,
                    query_embedding: None,
                };
                let res = execute_single_search_query(&pool, &uid, &count_query).await?;
                Ok::<_, KbError>((
                    idx,
                    KbSmartGroup {
                        id,
                        name,
                        user_id: row_user_id,
                        shared_team_id,
                        revision,
                        config,
                        match_count: res.total_count,
                        created_at,
                        updated_at,
                    },
                ))
            });

            if join_set.len() >= 4
                && let Some(joined) = join_set.join_next().await
            {
                let (done_idx, sg) = joined.map_err(|e| KbError::Internal(e.into()))??;
                results_by_idx[done_idx] = Some(sg);
            }
        }

        while let Some(joined) = join_set.join_next().await {
            let (done_idx, sg) = joined.map_err(|e| KbError::Internal(e.into()))??;
            results_by_idx[done_idx] = Some(sg);
        }

        for sg in results_by_idx.into_iter().flatten() {
            smart_groups.push(sg);
        }

        Ok(KbBootstrapResponse {
            default_database_id: default_db.id,
            inbox_count,
            databases,
            groups,
            smart_groups,
        })
    }

    pub(super) async fn create_database_impl(
        &self,
        user_id: &str,
        cmd: &CreateKbDatabaseCommand,
    ) -> Result<KbDatabase, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        if let Some(team_id) = cmd.team_id {
            let is_member = sqlx::query_scalar!(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM team_user WHERE user_id = $1 AND team_id = $2
                ) AS "is_member!"
                "#,
                user_id,
                team_id
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
            if !is_member {
                return Err(KbError::Unauthorized);
            }
        }

        let db_id = Uuid::now_v7();
        let root_project_id = Uuid::now_v7().to_string();
        let root_project_uuid =
            Uuid::parse_str(&root_project_id).map_err(|e| KbError::Internal(e.into()))?;
        let now = Utc::now();

        sqlx::query!(
            r#"
            INSERT INTO "Project" (id, name, "userId", "parentId", "createdAt", "updatedAt")
            VALUES ($1, $2, $3, NULL, NOW(), NOW())
            "#,
            &root_project_id,
            &cmd.name,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        insert_entity_access_row(
            &mut tx,
            &root_project_uuid,
            EntityType::Project,
            user_id,
            EntityAccessSourceType::User,
            AccessLevel::Owner,
        )
        .await
        .map_err(map_sqlx_error)?;

        if let Some(team_id) = cmd.team_id {
            insert_entity_access_row(
                &mut tx,
                &root_project_uuid,
                EntityType::Project,
                &team_id.to_string(),
                EntityAccessSourceType::Team,
                AccessLevel::Edit,
            )
            .await
            .map_err(map_sqlx_error)?;
        }

        let team_id_str = cmd.team_id.map(|id| id.to_string());
        sqlx::query!(
            r#"
            INSERT INTO kb_databases (id, user_id, team_id, root_project_id, name, description, is_default_inbox, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, FALSE, $7, $7)
            "#,
            db_id,
            user_id,
            team_id_str.as_deref(),
            &root_project_id,
            &cmd.name,
            &cmd.description,
            now
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;

        Ok(KbDatabase {
            id: db_id,
            user_id: user_id.to_string(),
            team_id: team_id_str,
            root_project_id,
            name: cmd.name.clone(),
            description: cmd.description.clone(),
            is_default_inbox: false,
            created_at: now,
            updated_at: now,
        })
    }

    pub(super) async fn create_group_impl(
        &self,
        user_id: &str,
        cmd: &CreateKbGroupCommand,
    ) -> Result<KbGroup, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        let db_row = sqlx::query!(
            r#"
            SELECT id, root_project_id
            FROM kb_databases
            WHERE id = $1 AND deleted_at IS NULL
            "#,
            cmd.database_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let parent_id = match &cmd.parent_group_id {
            Some(pg_id) => {
                let valid = sqlx::query_scalar!(
                    r#"
                    SELECT EXISTS (
                        SELECT 1 FROM kb_group_meta gm
                        JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
                        WHERE gm.project_id = $1 AND gm.kb_database_id = $2
                    ) AS "valid!"
                    "#,
                    pg_id,
                    cmd.database_id
                )
                .fetch_one(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
                if !valid {
                    return Err(KbError::NotFound);
                }
                pg_id.clone()
            }
            None => db_row.root_project_id.clone(),
        };

        if !check_project_edit_tx(&mut tx, user_id, &parent_id).await? {
            return Err(KbError::NotFound);
        }

        let project_id = Uuid::now_v7().to_string();
        let project_uuid = Uuid::parse_str(&project_id).map_err(|e| KbError::Internal(e.into()))?;
        let now = Utc::now();

        sqlx::query!(
            r#"
            INSERT INTO "Project" (id, name, "userId", "parentId", "createdAt", "updatedAt")
            VALUES ($1, $2, $3, $4, NOW(), NOW())
            "#,
            &project_id,
            &cmd.name,
            user_id,
            &parent_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        insert_entity_access_row(
            &mut tx,
            &project_uuid,
            EntityType::Project,
            user_id,
            EntityAccessSourceType::User,
            AccessLevel::Owner,
        )
        .await
        .map_err(map_sqlx_error)?;

        if let Ok(parent_uuid) = rox_uuid::string_to_uuid(&parent_id) {
            refuse_filing(&mut tx, &project_uuid, EntityType::Project, &parent_uuid)
                .await
                .map_err(map_sqlx_error)?;
            inherit_project_grants(&mut tx, &project_uuid, EntityType::Project, &parent_uuid)
                .await
                .map_err(map_sqlx_error)?;
        }

        sqlx::query!(
            r#"
            INSERT INTO kb_group_meta (project_id, kb_database_id, is_inbox_group, icon, created_at, updated_at)
            VALUES ($1, $2, FALSE, $3, $4, $4)
            "#,
            &project_id,
            cmd.database_id,
            cmd.icon.as_deref(),
            now
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;

        Ok(KbGroup {
            project_id,
            kb_database_id: cmd.database_id,
            parent_project_id: Some(parent_id),
            name: cmd.name.clone(),
            is_inbox_group: false,
            icon: cmd.icon.clone(),
            record_count: 0,
            created_at: now,
            updated_at: now,
        })
    }
}
