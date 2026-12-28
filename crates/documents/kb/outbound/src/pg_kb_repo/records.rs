//! Record capture, detail inspection, and filing/move persistence for [`super::PgKbRepo`].

use chrono::Utc;
use entity_access_db_utils::{
    AccessLevel, EntityAccessSourceType, EntityType, insert_entity_access_row,
    project_grants::{drop_project_grants, inherit_project_grants, refuse_filing_in},
    team_share,
};
use pgvector::Vector;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::PgKbRepo;
use super::access::{
    can_view_document_object, check_document_any_edit_tx, check_document_edit_tx,
    check_document_owner_tx, check_project_edit_tx, ensure_default_inbox_tx, map_sqlx_error,
    sync_outbound_mentions_tx,
};
use super::search::parse_tags_json;
use super::tags::apply_tags_tx;
use kb_core::{
    extractor::infer_mime_type,
    models::{
        CaptureSource, CreateKbRecordCommand, EmlParsedHeaders, ExtractedPayload, InboxState,
        KbError, KbLink, KbRecordBlobMeta, KbRecordDetail, KbRecordSummary, KbSeeAlsoItem,
        TagScope, UpdateKbRecordCommand, UpdateKbRecordTagsCommand, kb_record_uri,
    },
    ports::KbRepository as _,
};

#[derive(sqlx::FromRow)]
struct RecordDetailRow {
    id: String,
    kb_database_id: Uuid,
    group_id: Option<String>,
    group_name: Option<String>,
    replicant_group_ids: Vec<String>,
    name: String,
    file_type: String,
    mime_type: Option<String>,
    uploaded: bool,
    content_location: Option<String>,
    inbox_state: String,
    capture_source: String,
    source_url: Option<String>,
    source_object_id: Option<Uuid>,
    source_meta: serde_json::Value,
    byte_size: i64,
    content_sha256: Option<String>,
    extracted_text: String,
    created_at: chrono::DateTime<Utc>,
    updated_at: chrono::DateTime<Utc>,
    tags_json: serde_json::Value,
}

#[derive(sqlx::FromRow)]
struct BlobMetaRow {
    id: String,
    name: String,
    file_type: String,
    mime_type: Option<String>,
    uploaded: bool,
    content_location: Option<String>,
    content_sha256: Option<String>,
}

impl PgKbRepo {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn create_record_impl(
        &self,
        user_id: &str,
        cmd: &CreateKbRecordCommand,
        extracted: &ExtractedPayload,
    ) -> Result<KbRecordSummary, KbError> {
        // A block the caller cannot view answers like a missing one.
        if let Some(object_id) = cmd.source_object_id
            && !can_view_document_object(&self.pool, user_id, object_id).await?
        {
            return Err(KbError::NotFound);
        }

        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        let (kb_database_id, target_project_id, inbox_state) =
            match (cmd.database_id, &cmd.group_id) {
                (_, Some(gid)) => {
                    let meta = sqlx::query!(
                        r#"
                        SELECT gm.kb_database_id, gm.is_inbox_group
                        FROM kb_group_meta gm
                        JOIN kb_databases kb ON kb.id = gm.kb_database_id AND kb.deleted_at IS NULL
                        JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
                        WHERE gm.project_id = $1
                        "#,
                        gid
                    )
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(anyhow::Error::from)?
                    .ok_or(KbError::NotFound)?;
                    if !check_project_edit_tx(&mut tx, user_id, gid).await? {
                        return Err(KbError::NotFound);
                    }
                    let state = if meta.is_inbox_group {
                        InboxState::Inbox
                    } else {
                        InboxState::Filed
                    };
                    (meta.kb_database_id, gid.clone(), state)
                }
                (Some(db_id), None) => {
                    let db_row = sqlx::query!(
                        r#"
                        SELECT id, root_project_id
                        FROM kb_databases
                        WHERE id = $1 AND deleted_at IS NULL
                        "#,
                        db_id
                    )
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(anyhow::Error::from)?
                    .ok_or(KbError::NotFound)?;
                    if !check_project_edit_tx(&mut tx, user_id, &db_row.root_project_id).await? {
                        return Err(KbError::NotFound);
                    }
                    (db_row.id, db_row.root_project_id, InboxState::Inbox)
                }
                (None, None) => {
                    let (default_db, _) = ensure_default_inbox_tx(&mut tx, user_id).await?;
                    (default_db.id, default_db.root_project_id, InboxState::Inbox)
                }
            };

        let capture_source = cmd.capture_source.unwrap_or(CaptureSource::Upload);
        let now = Utc::now();
        let target_proj_uuid = rox_uuid::string_to_uuid(&target_project_id).ok();

        let (doc_id, final_name, final_file_type) = if let Some(existing_doc_id) = &cmd.document_id
        {
            let existing = sqlx::query!(
                r#"
                SELECT d.id, d.name, d."fileType", d."projectId"
                FROM "Document" d
                WHERE d.id = $1 AND d."deletedAt" IS NULL
                "#,
                existing_doc_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?
            .ok_or(KbError::NotFound)?;

            if !check_document_any_edit_tx(&mut tx, user_id, existing_doc_id).await? {
                return Err(KbError::NotFound);
            }

            // Prevent cross-database hijack/overwrite when already registered in another KB (#96).
            if let Some(existing_meta_db_id) = sqlx::query_scalar!(
                r#"SELECT kb_database_id FROM kb_record_meta WHERE document_id = $1"#,
                &existing.id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?
                && existing_meta_db_id != kb_database_id
            {
                return Err(KbError::Conflict(
                    "document is already captured in another KB database".into(),
                ));
            }

            let moves_project = existing.projectId.as_deref() != Some(target_project_id.as_str());
            if moves_project && !check_document_owner_tx(&mut tx, user_id, existing_doc_id).await? {
                return Err(KbError::Unauthorized);
            }

            if moves_project && let Ok(doc_uuid) = rox_uuid::string_to_uuid(&existing.id) {
                refuse_filing_in(
                    &mut tx,
                    &doc_uuid,
                    EntityType::Document,
                    Some(&target_project_id),
                )
                .await
                .map_err(map_sqlx_error)?;

                if let Some(old_proj_uuid) = existing
                    .projectId
                    .as_deref()
                    .and_then(|s| rox_uuid::string_to_uuid(s).ok())
                {
                    drop_project_grants(&mut tx, &doc_uuid, EntityType::Document, &old_proj_uuid)
                        .await
                        .map_err(map_sqlx_error)?;
                }
                if let Some(new_proj_uuid) = target_proj_uuid {
                    inherit_project_grants(
                        &mut tx,
                        &doc_uuid,
                        EntityType::Document,
                        &new_proj_uuid,
                    )
                    .await
                    .map_err(map_sqlx_error)?;
                }
            }

            let preserved_name = if extracted.name.trim().is_empty() {
                existing.name.clone()
            } else {
                extracted.name.clone()
            };
            let preserved_file_type = existing
                .fileType
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| extracted.file_type.clone());

            if extracted.uploaded {
                sqlx::query(
                    r#"
                    UPDATE "Document"
                    SET name = $2,
                        "fileType" = $3,
                        "projectId" = $4,
                        uploaded = TRUE,
                        "contentState" = 'ready',
                        "contentLocation" = 'object_storage',
                        "updatedAt" = NOW()
                    WHERE id = $1
                    "#,
                )
                .bind(&existing.id)
                .bind(&preserved_name)
                .bind(&preserved_file_type)
                .bind(&target_project_id)
                .execute(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
            } else {
                sqlx::query(
                    r#"
                    UPDATE "Document"
                    SET name = $2,
                        "fileType" = $3,
                        "projectId" = $4,
                        "updatedAt" = NOW()
                    WHERE id = $1
                    "#,
                )
                .bind(&existing.id)
                .bind(&preserved_name)
                .bind(&preserved_file_type)
                .bind(&target_project_id)
                .execute(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
            }

            (existing.id, preserved_name, preserved_file_type)
        } else {
            let new_doc_id = Uuid::now_v7().to_string();
            let doc_uuid = Uuid::parse_str(&new_doc_id).map_err(|e| KbError::Internal(e.into()))?;
            let resolved_name = if extracted.name.trim().is_empty() {
                "untitled".to_string()
            } else {
                extracted.name.clone()
            };
            let content_state = if extracted.uploaded {
                "ready"
            } else {
                "pending"
            };
            let doc_content_location: Option<&str> = extracted.uploaded.then_some("object_storage");

            sqlx::query(
                r#"
                INSERT INTO "Document" (
                    id, name, owner, "fileType", "projectId", uploaded, "contentState", "contentLocation", "createdAt", "updatedAt"
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())
                "#,
            )
            .bind(&new_doc_id)
            .bind(&resolved_name)
            .bind(user_id)
            .bind(&extracted.file_type)
            .bind(&target_project_id)
            .bind(extracted.uploaded)
            .bind(content_state)
            .bind(doc_content_location)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;

            insert_entity_access_row(
                &mut tx,
                &doc_uuid,
                EntityType::Document,
                user_id,
                EntityAccessSourceType::User,
                AccessLevel::Owner,
            )
            .await
            .map_err(map_sqlx_error)?;

            refuse_filing_in(
                &mut tx,
                &doc_uuid,
                EntityType::Document,
                Some(&target_project_id),
            )
            .await
            .map_err(map_sqlx_error)?;

            if let Some(new_proj_uuid) = target_proj_uuid {
                inherit_project_grants(&mut tx, &doc_uuid, EntityType::Document, &new_proj_uuid)
                    .await
                    .map_err(map_sqlx_error)?;
            }

            (new_doc_id, resolved_name, extracted.file_type.clone())
        };

        let emb = cmd.embedding.as_ref().map(|v| Vector::from(v.clone()));
        let persisted_mime: Option<&str> =
            (!extracted.mime_type.trim().is_empty()).then_some(extracted.mime_type.as_str());
        sqlx::query(
            r#"
            INSERT INTO kb_record_meta (
                document_id,
                kb_database_id,
                title_snapshot,
                inbox_state,
                capture_source,
                source_url,
                source_meta,
                byte_size,
                content_sha256,
                content_location,
                mime_type,
                extracted_text,
                embedding,
                source_object_id,
                created_at,
                updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $15)
            ON CONFLICT (document_id) DO UPDATE SET
                title_snapshot = EXCLUDED.title_snapshot,
                inbox_state = EXCLUDED.inbox_state,
                capture_source = EXCLUDED.capture_source,
                source_url = EXCLUDED.source_url,
                source_meta = EXCLUDED.source_meta,
                byte_size = EXCLUDED.byte_size,
                content_sha256 = EXCLUDED.content_sha256,
                content_location = COALESCE(EXCLUDED.content_location, kb_record_meta.content_location),
                mime_type = COALESCE(EXCLUDED.mime_type, kb_record_meta.mime_type),
                extracted_text = EXCLUDED.extracted_text,
                embedding = COALESCE(EXCLUDED.embedding, kb_record_meta.embedding),
                source_object_id = COALESCE(EXCLUDED.source_object_id, kb_record_meta.source_object_id),
                updated_at = NOW()
            "#,
        )
        .bind(&doc_id)
        .bind(kb_database_id)
        .bind(&final_name)
        .bind(inbox_state.as_str())
        .bind(capture_source.as_str())
        .bind(cmd.source_url.as_deref())
        .bind(&extracted.source_meta)
        .bind(extracted.byte_size)
        .bind(&extracted.content_sha256)
        .bind(extracted.content_location.as_deref())
        .bind(persisted_mime)
        .bind(&extracted.extracted_text)
        .bind(emb)
        .bind(cmd.source_object_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        if inbox_state == InboxState::Filed {
            sqlx::query(
                r#"
                DELETE FROM kb_record_groups
                WHERE record_id = $1 AND is_primary = TRUE AND group_id <> $2
                "#,
            )
            .bind(&doc_id)
            .bind(&target_project_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;

            sqlx::query(
                r#"
                INSERT INTO kb_record_groups (record_id, group_id, database_id, is_primary, created_at)
                VALUES ($1, $2, $3, TRUE, $4)
                ON CONFLICT (record_id, group_id) DO UPDATE SET
                    is_primary = TRUE,
                    database_id = EXCLUDED.database_id
                "#,
            )
            .bind(&doc_id)
            .bind(&target_project_id)
            .bind(kb_database_id)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        } else {
            sqlx::query(
                r#"DELETE FROM kb_record_groups WHERE record_id = $1 AND is_primary = TRUE"#,
            )
            .bind(&doc_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        let supplied_text = cmd.content.is_some() || cmd.html.is_some() || cmd.raw_eml.is_some();
        if cmd.document_id.is_none() || supplied_text {
            sync_outbound_mentions_tx(&mut tx, user_id, &doc_id, &extracted.mentioned_document_ids)
                .await?;
        }

        let tags = if !cmd.tags.is_empty() {
            apply_tags_tx(
                &mut tx,
                user_id,
                &doc_id,
                &UpdateKbRecordTagsCommand {
                    add: cmd.tags.clone(),
                    remove: vec![],
                    set_option_ids: None,
                    scope: Some(TagScope::User),
                },
            )
            .await?
        } else {
            vec![]
        };

        let group_name = if inbox_state == InboxState::Filed {
            sqlx::query_scalar!(
                r#"SELECT name FROM "Project" WHERE id = $1 AND "deletedAt" IS NULL"#,
                &target_project_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?
        } else {
            None
        };

        let replicant_group_ids: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT rg.group_id
            FROM kb_record_groups rg
            WHERE rg.record_id = $1 AND rg.is_primary = FALSE
            ORDER BY rg.created_at ASC, rg.group_id ASC
            "#,
        )
        .bind(&doc_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;

        let is_replicant = !replicant_group_ids.is_empty();
        Ok(KbRecordSummary {
            uri: kb_record_uri(&doc_id),
            id: doc_id,
            kb_database_id,
            group_id: (inbox_state == InboxState::Filed).then_some(target_project_id),
            group_name,
            replicant_group_ids,
            is_replicant,
            name: final_name,
            file_type: final_file_type,
            mime_type: persisted_mime.map(str::to_string),
            uploaded: extracted.uploaded,
            content_location: extracted.content_location.clone(),
            inbox_state,
            capture_source,
            source_url: cmd.source_url.clone(),
            byte_size: extracted.byte_size,
            snippet: extracted.snippet.clone(),
            rank: 1.0,
            tags,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn get_record_blob_meta_impl(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordBlobMeta, KbError> {
        let row = sqlx::query_as::<_, BlobMetaRow>(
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
                d.name,
                COALESCE(d."fileType", 'txt') AS file_type,
                rm.mime_type,
                d.uploaded,
                rm.content_location,
                rm.content_sha256
            FROM "Document" d
            JOIN kb_record_meta rm ON rm.document_id = d.id
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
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
                  OR EXISTS (
                      SELECT 1
                      FROM kb_record_groups rg
                      LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                      WHERE rg.record_id = d.id
                        AND rg.is_primary = FALSE
                        AND (
                            (rp.id IS NOT NULL AND rp."userId" = $1)
                            OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project'
                                  AND ea.entity_id::text = rg.group_id
                            )
                        )
                  )
              )
            "#,
        )
        .bind(user_id)
        .bind(document_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let mime_type = row
            .mime_type
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| infer_mime_type(&row.file_type, &[]));
        let content_location = if row.uploaded {
            row.content_location
        } else {
            None
        };

        Ok(KbRecordBlobMeta {
            document_id: row.id,
            file_name: row.name,
            file_type: row.file_type,
            mime_type,
            content_location,
            content_sha256: row.content_sha256,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn get_record_impl(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let row = sqlx::query_as::<_, RecordDetailRow>(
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
                rm.kb_database_id,
                CASE
                    WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                    WHEN p."userId" = $1 OR EXISTS (
                        SELECT 1 FROM entity_access ea
                        JOIN caller_sources cs ON cs.source_id = ea.source_id
                        WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                    ) THEN d."projectId"
                    ELSE NULL
                END AS group_id,
                CASE
                    WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                    WHEN p."userId" = $1 OR EXISTS (
                        SELECT 1 FROM entity_access ea
                        JOIN caller_sources cs ON cs.source_id = ea.source_id
                        WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                    ) THEN p.name
                    ELSE NULL
                END AS group_name,
                COALESCE((
                    SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC, rg.group_id ASC)
                    FROM kb_record_groups rg
                    JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                    WHERE rg.record_id = d.id
                      AND rg.is_primary = FALSE
                      AND (
                          rp."userId" = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = rg.group_id
                          )
                      )
                ), ARRAY[]::text[]) AS replicant_group_ids,
                d.name,
                COALESCE(d."fileType", 'txt') AS file_type,
                rm.mime_type,
                d.uploaded,
                rm.content_location,
                rm.inbox_state,
                rm.capture_source,
                rm.source_url,
                rm.source_object_id,
                rm.source_meta,
                rm.byte_size,
                rm.content_sha256,
                rm.extracted_text,
                (d."createdAt" AT TIME ZONE 'UTC') AS created_at,
                (d."updatedAt" AT TIME ZONE 'UTC') AS updated_at,
                COALESCE((
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'optionId', po.id,
                            'name', po.string_value,
                            'color', po.color
                        )
                        ORDER BY po.string_value
                    )
                    FROM entity_properties ep
                    CROSS JOIN LATERAL jsonb_array_elements_text(
                        CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                    ) AS opt_id(val)
                    JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                    JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                    WHERE ep.entity_id = d.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS tags_json
            FROM "Document" d
            JOIN kb_record_meta rm ON rm.document_id = d.id
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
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
                  OR EXISTS (
                      SELECT 1
                      FROM kb_record_groups rg
                      LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                      WHERE rg.record_id = d.id
                        AND rg.is_primary = FALSE
                        AND (
                            (rp.id IS NOT NULL AND rp."userId" = $1)
                            OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project'
                                  AND ea.entity_id::text = rg.group_id
                            )
                        )
                  )
              )
            "#,
        )
        .bind(user_id)
        .bind(document_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let outbound_rows = sqlx::query!(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT DISTINCT
                m.entity_type,
                m.entity_id,
                d.name AS target_name,
                d."fileType" AS target_file_type
            FROM comms_entity_mentions m
            JOIN "Document" d ON m.entity_type = 'document' AND d.id = m.entity_id AND d."deletedAt" IS NULL
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE m.source_entity_type = 'document'
              AND m.source_entity_id = $2
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          (p.id IS NOT NULL AND p."userId" = $1)
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                          )
                      )
                  )
              )
            ORDER BY d.name ASC
            "#,
            user_id,
            document_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let outbound_links: Vec<KbLink> = outbound_rows
            .into_iter()
            .map(|r| KbLink {
                uri: (r.entity_type == "document").then(|| kb_record_uri(&r.entity_id)),
                entity_type: r.entity_type,
                entity_id: r.entity_id,
                name: r.target_name,
                file_type: r.target_file_type,
            })
            .collect();

        // Restrict inbound links strictly to ACL-checked source documents (#1).
        let inbound_rows = sqlx::query!(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT DISTINCT
                m.source_entity_type,
                m.source_entity_id,
                d.name AS source_name,
                d."fileType" AS source_file_type
            FROM comms_entity_mentions m
            JOIN "Document" d
              ON m.source_entity_type = 'document'
             AND d.id = m.source_entity_id
             AND d."deletedAt" IS NULL
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE m.entity_type = 'document'
              AND m.entity_id = $2
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          (p.id IS NOT NULL AND p."userId" = $1)
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                          )
                      )
                  )
              )
            ORDER BY d.name ASC
            "#,
            user_id,
            document_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let inbound_links: Vec<KbLink> = inbound_rows
            .into_iter()
            .map(|r| KbLink {
                uri: Some(kb_record_uri(&r.source_entity_id)),
                entity_type: r.source_entity_type,
                entity_id: r.source_entity_id,
                name: r.source_name,
                file_type: r.source_file_type,
            })
            .collect();

        let seed_text = format!(
            "{} {}",
            row.name,
            row.extracted_text
                .split_whitespace()
                .take(32)
                .collect::<Vec<_>>()
                .join(" ")
        );
        let see_also_rows = sqlx::query!(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            ),
            ref_doc AS (
                SELECT rm.document_id, rm.embedding
                FROM kb_record_meta rm
                WHERE rm.document_id = $2
            ),
            ref_tags AS (
                SELECT DISTINCT opt_id.val AS option_id
                FROM entity_properties ep
                CROSS JOIN LATERAL jsonb_array_elements_text(
                    CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                ) AS opt_id(val)
                JOIN property_definitions pd
                  ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                WHERE ep.entity_id = $2
                  AND ep.entity_type = 'DOCUMENT'::property_entity_type
                  AND (
                      (pd.team_id IS NULL AND pd.user_id = $1)
                      OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                  )
            ),
            ref_links AS (
                SELECT entity_id AS neighbor_id FROM comms_entity_mentions
                WHERE source_entity_type = 'document' AND source_entity_id = $2 AND entity_type = 'document'
                UNION
                SELECT source_entity_id AS neighbor_id FROM comms_entity_mentions
                WHERE entity_type = 'document' AND entity_id = $2 AND source_entity_type = 'document'
            ),
            seed_q AS (
                SELECT (plainto_tsquery('simple', $3) || plainto_tsquery('english', $3)) AS q
            ),
            candidate_ids AS (
                (
                    SELECT rm2.document_id
                    FROM kb_record_meta rm2, seed_q
                    WHERE rm2.document_id <> $2 AND rm2.search_tsv @@ seed_q.q
                    LIMIT 100
                )
                UNION
                SELECT rl.neighbor_id AS document_id FROM ref_links rl
                UNION
                (
                    SELECT rm2.document_id
                    FROM kb_record_meta rm2
                    CROSS JOIN ref_doc
                    JOIN "Document" d2 ON d2.id = rm2.document_id AND d2."deletedAt" IS NULL
                    LEFT JOIN "Project" p2 ON p2.id = d2."projectId" AND p2."deletedAt" IS NULL
                    WHERE ref_doc.embedding IS NOT NULL
                      AND rm2.embedding IS NOT NULL
                      AND rm2.document_id <> $2
                      AND (
                          d2.owner = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'document' AND ea.entity_id::text = d2.id
                          )
                          OR (
                              d2."projectId" IS NOT NULL
                              AND (
                                  (p2.id IS NOT NULL AND p2."userId" = $1)
                                  OR EXISTS (
                                      SELECT 1 FROM entity_access ea
                                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                                      WHERE ea.entity_type = 'project' AND ea.entity_id::text = d2."projectId"
                                  )
                              )
                          )
                      )
                    ORDER BY rm2.embedding <=> ref_doc.embedding ASC
                    LIMIT 50
                )
                UNION
                (
                    SELECT ep.entity_id AS document_id
                    FROM entity_properties ep
                    CROSS JOIN LATERAL jsonb_array_elements_text(
                        CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                    ) AS opt_id(val)
                    JOIN ref_tags rt ON rt.option_id = opt_id.val
                    WHERE ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND ep.entity_id <> $2
                    LIMIT 100
                )
            ),
            candidates AS (
                SELECT
                    d.id AS id,
                    d.name AS name,
                    COALESCE(d."fileType", 'txt') AS file_type,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN d."projectId"
                        ELSE NULL
                    END AS group_id,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN p.name
                        ELSE NULL
                    END AS group_name,
                    d."updatedAt" AS updated_at,
                    COALESCE((
                        SELECT ARRAY_AGG(DISTINCT opt_id.val)
                        FROM entity_properties ep
                        CROSS JOIN LATERAL jsonb_array_elements_text(
                            CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                        ) AS opt_id(val)
                        JOIN property_definitions pd
                          ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                        WHERE ep.entity_id = d.id
                          AND ep.entity_type = 'DOCUMENT'::property_entity_type
                          AND (
                              (pd.team_id IS NULL AND pd.user_id = $1)
                              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                          )
                    ), ARRAY[]::text[]) AS candidate_tag_ids,
                    (
                        CASE
                            WHEN ref_doc.embedding IS NOT NULL AND rm.embedding IS NOT NULL THEN
                                GREATEST(
                                    ts_rank_cd(rm.search_tsv, seed_q.q, 32)::float8,
                                    GREATEST(0.0, 1.0 - (rm.embedding <=> ref_doc.embedding))
                                )
                            ELSE LEAST(1.0, ts_rank_cd(rm.search_tsv, seed_q.q, 32)::float8)
                        END
                    ) AS lexical_or_vec,
                    CASE WHEN EXISTS (SELECT 1 FROM ref_links rl WHERE rl.neighbor_id = d.id) THEN 1.0::float8 ELSE 0.0::float8 END AS link_overlap
                FROM candidate_ids cid
                JOIN kb_record_meta rm ON rm.document_id = cid.document_id
                CROSS JOIN ref_doc
                CROSS JOIN seed_q
                JOIN "Document" d ON d.id = rm.document_id
                LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
                WHERE d.id <> $2
                  AND d."deletedAt" IS NULL
                  AND (
                      d.owner = $1
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                      )
                      OR (
                          d."projectId" IS NOT NULL
                          AND (
                              (p.id IS NOT NULL AND p."userId" = $1)
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                              )
                          )
                      )
                  )
            ),
            scored AS (
                SELECT
                    c.id AS id,
                    c.name AS name,
                    c.file_type AS file_type,
                    c.group_id AS group_id,
                    c.group_name AS group_name,
                    c.updated_at AS updated_at,
                    LEAST(1.0, ROUND((
                        0.50 * c.lexical_or_vec
                        + 0.30 * COALESCE((
                            SELECT (COUNT(*) FILTER (WHERE t_id IN (SELECT option_id FROM ref_tags)))::float8
                                / NULLIF(
                                    (SELECT COUNT(*) FROM (
                                        SELECT unnest(c.candidate_tag_ids) AS t_id
                                        UNION
                                        SELECT option_id FROM ref_tags
                                    ) u),
                                    0
                                )
                            FROM unnest(c.candidate_tag_ids) AS t_id
                        ), 0.0)
                        + 0.20 * c.link_overlap
                    )::numeric, 4))::float8 AS rank
                FROM candidates c
            )
            SELECT
                s.id AS "id!",
                s.name AS "name!",
                s.file_type AS "file_type!",
                s.group_id,
                s.group_name,
                s.rank AS "rank!",
                COALESCE((
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'optionId', po.id,
                            'name', po.string_value,
                            'color', po.color
                        )
                        ORDER BY po.string_value
                    )
                    FROM entity_properties ep
                    CROSS JOIN LATERAL jsonb_array_elements_text(
                        CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                    ) AS opt_id(val)
                    JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                    JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                    WHERE ep.entity_id = s.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS "tags_json!"
            FROM scored s
            WHERE s.rank > 0.0
            ORDER BY s.rank DESC, s.updated_at DESC
            LIMIT 10
            "#,
            user_id,
            document_id,
            seed_text
        )
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let see_also = see_also_rows
            .into_iter()
            .map(|r| KbSeeAlsoItem {
                uri: kb_record_uri(&r.id),
                id: r.id,
                name: r.name,
                file_type: r.file_type,
                group_id: r.group_id,
                group_name: r.group_name,
                rank: r.rank,
                tags: parse_tags_json(&r.tags_json),
            })
            .collect();

        let eml_headers = row
            .source_meta
            .get("eml")
            .and_then(|v| serde_json::from_value::<EmlParsedHeaders>(v.clone()).ok());

        let source_object_id = match row.source_object_id {
            Some(id) if can_view_document_object(&self.pool, user_id, id).await? => Some(id),
            _ => None,
        };

        let is_replicant = !row.replicant_group_ids.is_empty();
        let is_uploaded = row.uploaded && row.content_location.is_some();
        let content_location = is_uploaded.then_some(row.content_location).flatten();

        Ok(KbRecordDetail {
            uri: kb_record_uri(&row.id),
            id: row.id,
            kb_database_id: row.kb_database_id,
            group_id: row.group_id,
            group_name: row.group_name,
            replicant_group_ids: row.replicant_group_ids,
            is_replicant,
            name: row.name,
            file_type: row.file_type,
            mime_type: row.mime_type,
            uploaded: is_uploaded,
            content_location,
            inbox_state: InboxState::parse(&row.inbox_state)?,
            capture_source: CaptureSource::parse(&row.capture_source)?,
            source_url: row.source_url,
            source_object_id,
            source_meta: row.source_meta,
            eml_headers,
            byte_size: row.byte_size,
            content_sha256: row.content_sha256,
            extracted_text: row.extracted_text,
            tags: parse_tags_json(&row.tags_json),
            inbound_links,
            outbound_links,
            see_also,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn update_record_impl(
        &self,
        user_id: &str,
        document_id: &str,
        cmd: &UpdateKbRecordCommand,
        mentioned_document_ids: Option<&[String]>,
        embedding: Option<&[f32]>,
        content_location: Option<&str>,
    ) -> Result<KbRecordDetail, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        if !check_document_edit_tx(&mut tx, user_id, document_id).await? {
            return Err(KbError::NotFound);
        }

        let current_meta = sqlx::query!(
            r#"
            SELECT rm.kb_database_id, rm.inbox_state, d."projectId" AS current_project_id
            FROM kb_record_meta rm
            JOIN "Document" d ON d.id = rm.document_id
            WHERE rm.document_id = $1 AND d."deletedAt" IS NULL
            "#,
            document_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let mut next_project_id: Option<String> = None;
        let mut next_db_id = current_meta.kb_database_id;
        let mut next_inbox_state = cmd
            .inbox_state
            .map(|s| s.as_str().to_string())
            .unwrap_or(current_meta.inbox_state);

        if cmd.clear_group {
            let root_project_id = sqlx::query_scalar!(
                r#"SELECT root_project_id FROM kb_databases WHERE id = $1"#,
                current_meta.kb_database_id
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
            next_project_id = Some(root_project_id);
            if cmd.inbox_state.is_none() {
                next_inbox_state = InboxState::Inbox.as_str().to_string();
            }
        } else if let Some(dest_group_id) = cmd.group_id.as_deref().filter(|s| !s.trim().is_empty())
        {
            let dest_meta = sqlx::query!(
                r#"
                SELECT gm.kb_database_id, gm.is_inbox_group
                FROM kb_group_meta gm
                JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
                WHERE gm.project_id = $1
                "#,
                dest_group_id
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?
            .ok_or(KbError::NotFound)?;

            if !check_project_edit_tx(&mut tx, user_id, dest_group_id).await? {
                return Err(KbError::NotFound);
            }
            next_project_id = Some(dest_group_id.to_string());
            next_db_id = dest_meta.kb_database_id;
            if dest_meta.is_inbox_group {
                next_inbox_state = InboxState::Inbox.as_str().to_string();
            } else if cmd.inbox_state.is_none() {
                next_inbox_state = InboxState::Filed.as_str().to_string();
            }
        }

        if let Some(target_project) = &next_project_id {
            let changes_project =
                current_meta.current_project_id.as_deref() != Some(target_project.as_str());
            let changes_db = next_db_id != current_meta.kb_database_id;
            if (changes_project || changes_db)
                && !check_document_owner_tx(&mut tx, user_id, document_id).await?
            {
                return Err(KbError::Unauthorized);
            }
            if changes_project && let Ok(doc_uuid) = rox_uuid::string_to_uuid(document_id) {
                refuse_filing_in(
                    &mut tx,
                    &doc_uuid,
                    EntityType::Document,
                    Some(target_project),
                )
                .await
                .map_err(map_sqlx_error)?;

                if let Some(old_proj_uuid) = current_meta
                    .current_project_id
                    .as_deref()
                    .and_then(|s| rox_uuid::string_to_uuid(s).ok())
                {
                    drop_project_grants(&mut tx, &doc_uuid, EntityType::Document, &old_proj_uuid)
                        .await
                        .map_err(map_sqlx_error)?;
                }
                if let Ok(new_proj_uuid) = rox_uuid::string_to_uuid(target_project) {
                    inherit_project_grants(
                        &mut tx,
                        &doc_uuid,
                        EntityType::Document,
                        &new_proj_uuid,
                    )
                    .await
                    .map_err(map_sqlx_error)?;
                }
            }
        }

        if let Some(name) = &cmd.name {
            sqlx::query!(
                r#"UPDATE "Document" SET name = $2, "updatedAt" = NOW() WHERE id = $1"#,
                document_id,
                name
            )
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;

            sqlx::query!(
                r#"UPDATE kb_record_meta SET title_snapshot = $2, updated_at = NOW() WHERE document_id = $1"#,
                document_id,
                name
            )
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        if let Some(project_id) = &next_project_id {
            sqlx::query!(
                r#"UPDATE "Document" SET "projectId" = $2, "updatedAt" = NOW() WHERE id = $1"#,
                document_id,
                project_id
            )
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        if let Some(content) = &cmd.content {
            // Preserve plain/Markdown angle brackets verbatim without HTML sniffing (#68).
            let mut hasher = Sha256::new();
            hasher.update(content.as_bytes());
            let sha = hex::encode(hasher.finalize());
            let byte_size = content.len() as i64;
            sqlx::query!(
                r#"
                UPDATE kb_record_meta
                SET extracted_text = $2,
                    byte_size = $3,
                    content_sha256 = $4,
                    updated_at = NOW()
                WHERE document_id = $1
                "#,
                document_id,
                content,
                byte_size,
                sha
            )
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;

            if let Some(ids) = mentioned_document_ids {
                sync_outbound_mentions_tx(&mut tx, user_id, document_id, ids).await?;
            }
        }

        if let Some(loc) = content_location {
            sqlx::query(
                r#"
                UPDATE "Document"
                SET uploaded = TRUE,
                    "contentState" = 'ready',
                    "contentLocation" = 'object_storage',
                    "updatedAt" = NOW()
                WHERE id = $1
                "#,
            )
            .bind(document_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;

            sqlx::query(
                r#"
                UPDATE kb_record_meta
                SET content_location = $2,
                    mime_type = COALESCE(mime_type, 'text/markdown; charset=utf-8'),
                    updated_at = NOW()
                WHERE document_id = $1
                "#,
            )
            .bind(document_id)
            .bind(loc)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        if let Some(emb_slice) = embedding {
            let vec = Vector::from(emb_slice.to_vec());
            sqlx::query(
                r#"
                UPDATE kb_record_meta
                SET embedding = $2,
                    updated_at = NOW()
                WHERE document_id = $1
                "#,
            )
            .bind(document_id)
            .bind(vec)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        if next_db_id != current_meta.kb_database_id {
            sqlx::query(
                r#"DELETE FROM kb_record_groups WHERE record_id = $1 AND database_id <> $2"#,
            )
            .bind(document_id)
            .bind(next_db_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        if let Some(project_id) = &next_project_id {
            if next_inbox_state == InboxState::Filed.as_str() {
                sqlx::query(
                    r#"
                    DELETE FROM kb_record_groups
                    WHERE record_id = $1 AND is_primary = TRUE AND group_id <> $2
                    "#,
                )
                .bind(document_id)
                .bind(project_id)
                .execute(&mut *tx)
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
                .bind(project_id)
                .bind(next_db_id)
                .execute(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
            } else {
                sqlx::query(
                    r#"DELETE FROM kb_record_groups WHERE record_id = $1 AND is_primary = TRUE"#,
                )
                .bind(document_id)
                .execute(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
            }
        } else if next_inbox_state != InboxState::Filed.as_str() {
            sqlx::query(
                r#"DELETE FROM kb_record_groups WHERE record_id = $1 AND is_primary = TRUE"#,
            )
            .bind(document_id)
            .execute(&mut *tx)
            .await
            .map_err(anyhow::Error::from)?;
        }

        // Keep "Document"."updatedAt" fresh on content/state edits (#69).
        sqlx::query!(
            r#"UPDATE "Document" SET "updatedAt" = NOW() WHERE id = $1"#,
            document_id
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        sqlx::query!(
            r#"
            UPDATE kb_record_meta
            SET kb_database_id = $2,
                inbox_state = $3,
                updated_at = NOW()
            WHERE document_id = $1
            "#,
            document_id,
            next_db_id,
            next_inbox_state
        )
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        tx.commit().await.map_err(anyhow::Error::from)?;

        self.get_record(user_id, document_id).await
    }
}
