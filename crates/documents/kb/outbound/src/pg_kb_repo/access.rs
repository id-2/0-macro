//! Database access and transactional helper functions for [`super::PgKbRepo`].

use agent_attribution::context::SharingRefused;
use chrono::Utc;
use entity_access_db_utils::{AccessLevel, EntityAccessSourceType, EntityType};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use kb_core::models::{KbDatabase, KbError};

pub(super) fn map_sqlx_error(err: sqlx::Error) -> KbError {
    if let sqlx::Error::InvalidArgument(ref msg) = err
        && msg == SharingRefused::MESSAGE
    {
        return KbError::Unauthorized;
    }
    KbError::Internal(err.into())
}

/// The caller's default Inbox and whether this call created it.
pub(super) async fn ensure_default_inbox_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<(KbDatabase, bool), KbError> {
    if let Some(existing) = sqlx::query!(
        r#"
        SELECT id, user_id, team_id, root_project_id, name, description, is_default_inbox, created_at, updated_at
        FROM kb_databases
        WHERE user_id = $1 AND is_default_inbox = TRUE AND deleted_at IS NULL
        LIMIT 1
        "#,
        user_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    {
        return Ok((KbDatabase {
            id: existing.id,
            user_id: existing.user_id,
            team_id: existing.team_id,
            root_project_id: existing.root_project_id,
            name: existing.name,
            description: existing.description,
            is_default_inbox: existing.is_default_inbox,
            created_at: existing.created_at,
            updated_at: existing.updated_at,
        }, false));
    }

    let db_id = Uuid::now_v7();
    let root_project_id = Uuid::now_v7().to_string();
    let now = Utc::now();

    sqlx::query!(
        r#"
        INSERT INTO "Project" (id, name, "userId", "parentId", "createdAt", "updatedAt")
        VALUES ($1, 'Inbox', $2, NULL, NOW(), NOW())
        "#,
        &root_project_id,
        user_id
    )
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    let root_project_uuid =
        Uuid::parse_str(&root_project_id).map_err(|e| KbError::Internal(e.into()))?;
    entity_access_db_utils::insert_entity_access_row(
        tx,
        &root_project_uuid,
        EntityType::Project,
        user_id,
        EntityAccessSourceType::User,
        AccessLevel::Owner,
    )
    .await
    .map_err(map_sqlx_error)?;

    let inserted = sqlx::query!(
        r#"
        INSERT INTO kb_databases (id, user_id, team_id, root_project_id, name, description, is_default_inbox, created_at, updated_at)
        VALUES ($1, $2, NULL, $3, 'Inbox', 'Universal Inbox', TRUE, $4, $4)
        ON CONFLICT (user_id) WHERE is_default_inbox = TRUE AND deleted_at IS NULL
        DO NOTHING
        "#,
        db_id,
        user_id,
        &root_project_id,
        now
    )
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    if inserted.rows_affected() == 0 {
        sqlx::query!(
            r#"DELETE FROM entity_access WHERE entity_type = 'project' AND entity_id = $1"#,
            root_project_uuid
        )
        .execute(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
        sqlx::query!(r#"DELETE FROM "Project" WHERE id = $1"#, &root_project_id)
            .execute(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;
        let winner = sqlx::query!(
            r#"
            SELECT id, user_id, team_id, root_project_id, name, description, is_default_inbox, created_at, updated_at
            FROM kb_databases
            WHERE user_id = $1 AND is_default_inbox = TRUE AND deleted_at IS NULL
            LIMIT 1
            "#,
            user_id
        )
        .fetch_optional(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or_else(|| KbError::Internal(anyhow::anyhow!("failed to resolve default inbox db")))?;

        return Ok((
            KbDatabase {
                id: winner.id,
                user_id: winner.user_id,
                team_id: winner.team_id,
                root_project_id: winner.root_project_id,
                name: winner.name,
                description: winner.description,
                is_default_inbox: winner.is_default_inbox,
                created_at: winner.created_at,
                updated_at: winner.updated_at,
            },
            false,
        ));
    }

    sqlx::query!(
        r#"
        INSERT INTO kb_group_meta (project_id, kb_database_id, is_inbox_group, icon, created_at, updated_at)
        VALUES ($1, $2, TRUE, 'inbox', $3, $3)
        ON CONFLICT (project_id) DO NOTHING
        "#,
        &root_project_id,
        db_id,
        now
    )
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    Ok((
        KbDatabase {
            id: db_id,
            user_id: user_id.to_string(),
            team_id: None,
            root_project_id,
            name: "Inbox".to_string(),
            description: "Universal Inbox".to_string(),
            is_default_inbox: true,
            created_at: now,
            updated_at: now,
        },
        true,
    ))
}

pub(super) async fn check_project_edit_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    project_id: &str,
) -> Result<bool, KbError> {
    let allowed = sqlx::query_scalar!(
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
            FROM "Project" p
            WHERE p.id = $2
              AND p."deletedAt" IS NULL
              AND (
                  p."userId" = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'project'
                        AND ea.entity_id::text = p.id
                        AND ea.access_level IN ('edit'::"AccessLevel", 'owner'::"AccessLevel")
                  )
              )
        ) AS "allowed!"
        "#,
        user_id,
        project_id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;
    Ok(allowed)
}

pub(super) async fn check_document_edit_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
) -> Result<bool, KbError> {
    let allowed = sqlx::query_scalar!(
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
            FROM "Document" d
            JOIN kb_record_meta rm ON rm.document_id = d.id
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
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
                              WHERE p.id = d."projectId"
                                AND p."userId" = $1
                                AND p."deletedAt" IS NULL
                          )
                          OR EXISTS (
                              SELECT 1
                              FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = d."projectId"
                                AND ea.access_level IN ('edit'::"AccessLevel", 'owner'::"AccessLevel")
                          )
                      )
                  )
              )
        ) AS "allowed!"
        "#,
        user_id,
        document_id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;
    Ok(allowed)
}

pub(super) async fn check_document_any_edit_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
) -> Result<bool, KbError> {
    let allowed = sqlx::query_scalar!(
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
            FROM "Document" d
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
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
                              WHERE p.id = d."projectId"
                                AND p."userId" = $1
                                AND p."deletedAt" IS NULL
                          )
                          OR EXISTS (
                              SELECT 1
                              FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = d."projectId"
                                AND ea.access_level IN ('edit'::"AccessLevel", 'owner'::"AccessLevel")
                          )
                      )
                  )
              )
        ) AS "allowed!"
        "#,
        user_id,
        document_id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;
    Ok(allowed)
}

pub(super) async fn check_document_owner_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
) -> Result<bool, KbError> {
    let is_owner = sqlx::query_scalar!(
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
            FROM "Document" d
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document'
                        AND ea.entity_id::text = d.id
                        AND ea.access_level = 'owner'::"AccessLevel"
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
                              SELECT 1
                              FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = d."projectId"
                                AND ea.access_level = 'owner'::"AccessLevel"
                          )
                      )
                  )
              )
        ) AS "is_owner!"
        "#,
        user_id,
        document_id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;
    Ok(is_owner)
}

/// Whether a registered document object exists and the caller can view the
/// document that holds it now. Runs in a transaction of its own: the cost
/// grows with the caller's teams and channels, so a timeout bounds it.
pub(super) async fn can_view_document_object(
    pool: &PgPool,
    user_id: &str,
    object_id: Uuid,
) -> Result<bool, KbError> {
    let mut tx = pool.begin().await.map_err(anyhow::Error::from)?;
    sqlx::query!("SET LOCAL statement_timeout = '5s'")
        .execute(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;
    let allowed = sqlx::query_scalar!(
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
            FROM document_object o
            JOIN "Document" d ON d.id = o.document_id
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE o.id = $2
              AND d."deletedAt" IS NULL
              AND (
                  d.owner = $1
                  OR p."userId" = $1
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document'
                        AND ea.entity_id::text = d.id
                  )
                  OR EXISTS (
                      SELECT 1
                      FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'project'
                        AND ea.entity_id::text = p.id
                  )
              )
        ) AS "allowed!"
        "#,
        user_id,
        object_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(anyhow::Error::from)?;
    tx.commit().await.map_err(anyhow::Error::from)?;
    Ok(allowed)
}

pub(super) async fn sync_outbound_mentions_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    source_document_id: &str,
    mentioned_document_ids: &[String],
) -> Result<(), KbError> {
    sqlx::query!(
        r#"
        DELETE FROM comms_entity_mentions
        WHERE source_entity_type = 'document'
          AND source_entity_id = $1
          AND entity_type = 'document'
        "#,
        source_document_id
    )
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    if mentioned_document_ids.is_empty() {
        return Ok(());
    }

    let valid_targets = sqlx::query_scalar!(
        r#"
        SELECT id FROM "Document"
        WHERE id = ANY($1)
          AND id <> $2
          AND "deletedAt" IS NULL
        "#,
        mentioned_document_ids,
        source_document_id
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    for target_id in valid_targets {
        let mention_id = Uuid::now_v7();
        sqlx::query!(
            r#"
            INSERT INTO comms_entity_mentions (
                id, entity_type, entity_id, source_entity_type, source_entity_id, user_id
            )
            VALUES ($1, 'document', $2, 'document', $3, $4)
            "#,
            mention_id,
            &target_id,
            source_document_id,
            user_id
        )
        .execute(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
    }

    Ok(())
}
