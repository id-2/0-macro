//! Database, Universal Inbox bootstrap, and Group persistence for [`super::PgKbRepo`].

use chrono::Utc;
use uuid::Uuid;

use super::PgKbRepo;
use super::access::{check_project_edit_tx, ensure_default_inbox_tx};
use crate::domain::models::{
    CreateKbDatabaseCommand, CreateKbGroupCommand, KB_SMART_GROUP_KIND, KbBootstrapResponse,
    KbDatabase, KbError, KbGroup, KbSmartGroup,
};

impl PgKbRepo {
    pub(super) async fn bootstrap_impl(
        &self,
        user_id: &str,
    ) -> Result<KbBootstrapResponse, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let default_db = ensure_default_inbox_tx(&mut tx, user_id).await?;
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
                  kb.user_id = $1
                  OR p."userId" = $1
                  OR (kb.team_id IS NOT NULL AND kb.team_id IN (SELECT team_id::text FROM team_user WHERE user_id = $1))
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
        let group_rows = if db_ids.is_empty() {
            Vec::new()
        } else {
            sqlx::query!(
                r#"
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
                        SELECT COUNT(*)
                        FROM "Document" d
                        JOIN kb_record_meta rm ON rm.document_id = d.id
                        WHERE d."projectId" = gm.project_id
                          AND d."deletedAt" IS NULL
                          AND (NOT gm.is_inbox_group OR rm.inbox_state = 'inbox')
                    ) AS "record_count!"
                FROM kb_group_meta gm
                JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
                WHERE gm.kb_database_id = ANY($1)
                ORDER BY gm.is_inbox_group DESC, p.name ASC
                "#,
                &db_ids
            )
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
                      AND EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'project'
                            AND ea.entity_id::text = d."projectId"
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
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT
                sv.id,
                sv.name,
                sv.user_id,
                sv.shared_team_id,
                sv.revision,
                sv.config,
                sv.created_at,
                sv.updated_at,
                counts.cnt AS "match_count!"
            FROM saved_view sv
            LEFT JOIN saved_view_position svp
              ON svp.saved_view_id = sv.id AND svp.user_id = $1
            CROSS JOIN LATERAL (
                SELECT COUNT(*) AS cnt
                FROM kb_record_meta rm
                JOIN "Document" d ON d.id = rm.document_id
                WHERE d."deletedAt" IS NULL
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
                              EXISTS (
                                  SELECT 1 FROM "Project" p
                                  WHERE p.id = d."projectId"
                                    AND p."userId" = $1
                                    AND p."deletedAt" IS NULL
                              )
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project'
                                    AND ea.entity_id::text = d."projectId"
                              )
                          )
                      )
                  )
                  AND (
                      NULLIF(sv.config->'predicate'->>'databaseId', '') IS NULL
                      OR rm.kb_database_id::text = sv.config->'predicate'->>'databaseId'
                  )
                  AND (
                      NULLIF(sv.config->'predicate'->>'groupId', '') IS NULL
                      OR d."projectId" = sv.config->'predicate'->>'groupId'
                  )
                  AND (
                      NULLIF(sv.config->'predicate'->>'inboxState', '') IS NULL
                      OR rm.inbox_state = sv.config->'predicate'->>'inboxState'
                  )
                  AND (
                      jsonb_typeof(sv.config->'predicate'->'fileTypes') IS DISTINCT FROM 'array'
                      OR jsonb_array_length(sv.config->'predicate'->'fileTypes') = 0
                      OR lower(COALESCE(d."fileType", '')) = ANY (
                          SELECT lower(ft)
                          FROM jsonb_array_elements_text(sv.config->'predicate'->'fileTypes') AS ft
                      )
                  )
                  AND (
                      (
                          (jsonb_typeof(sv.config->'predicate'->'tagNames') IS DISTINCT FROM 'array'
                           OR jsonb_array_length(sv.config->'predicate'->'tagNames') = 0)
                          AND
                          (jsonb_typeof(sv.config->'predicate'->'tagOptionIds') IS DISTINCT FROM 'array'
                           OR jsonb_array_length(sv.config->'predicate'->'tagOptionIds') = 0)
                      )
                      OR EXISTS (
                          SELECT 1
                          FROM entity_properties ep
                          CROSS JOIN LATERAL jsonb_array_elements_text(
                              CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                          ) AS opt_id(val)
                          JOIN property_definitions pd
                            ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                          JOIN property_options po
                            ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                          WHERE ep.entity_id = d.id
                            AND ep.entity_type = 'DOCUMENT'::property_entity_type
                            AND (
                                (jsonb_typeof(sv.config->'predicate'->'tagNames') = 'array'
                                 AND lower(po.string_value) = ANY (
                                     SELECT lower(tn)
                                     FROM jsonb_array_elements_text(sv.config->'predicate'->'tagNames') AS tn
                                 ))
                                OR
                                (jsonb_typeof(sv.config->'predicate'->'tagOptionIds') = 'array'
                                 AND po.id::text = ANY (
                                     SELECT tid
                                     FROM jsonb_array_elements_text(sv.config->'predicate'->'tagOptionIds') AS tid
                                 ))
                            )
                      )
                  )
                  AND (
                      NULLIF(btrim(sv.config->'predicate'->>'query'), '') IS NULL
                      OR rm.search_tsv @@ (
                          websearch_to_tsquery('simple', btrim(sv.config->'predicate'->>'query')) ||
                          websearch_to_tsquery('english', btrim(sv.config->'predicate'->>'query'))
                      )
                      OR d.name ILIKE '%' || btrim(sv.config->'predicate'->>'query') || '%'
                  )
            ) AS counts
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

        let smart_groups = sg_rows
            .into_iter()
            .map(|r| KbSmartGroup {
                id: r.id,
                name: r.name,
                user_id: r.user_id,
                shared_team_id: r.shared_team_id,
                revision: r.revision,
                config: serde_json::from_value(r.config).unwrap_or_default(),
                match_count: r.match_count,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();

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

        sqlx::query!(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'project', $2, 'user'::entity_access_source_type, 'owner'::"AccessLevel")
            ON CONFLICT DO NOTHING
            "#,
            root_project_uuid,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        if let Some(team_id) = cmd.team_id {
            sqlx::query!(
                r#"
                INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
                VALUES ($1, 'project', $2, 'team'::entity_access_source_type, 'edit'::"AccessLevel")
                ON CONFLICT DO NOTHING
                "#,
                root_project_uuid,
                team_id.to_string()
            )
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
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

        sqlx::query!(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'project', $2, 'user'::entity_access_source_type, 'owner'::"AccessLevel")
            ON CONFLICT DO NOTHING
            "#,
            project_uuid,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        sqlx::query!(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level, granted_from_project_id)
            SELECT $1, 'project', ea.source_id, ea.source_type, ea.access_level, $2
            FROM entity_access ea
            WHERE ea.entity_type = 'project'
              AND ea.entity_id::text = $2
              AND ea.source_id <> $3
            ON CONFLICT DO NOTHING
            "#,
            project_uuid,
            &parent_id,
            user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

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
