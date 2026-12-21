//! Replicant multi-group membership persistence (`kb_record_groups`).

use entity_access_db_utils::{EntityType, project_grants::refuse_filing_in, team_share};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::PgKbRepo;
use super::access::{check_document_edit_tx, check_project_edit_tx, map_sqlx_error};
use kb_core::{
    models::{KbError, KbRecordDetail},
    ports::KbRepository as _,
};

#[derive(sqlx::FromRow)]
struct RecordDbRow {
    kb_database_id: Uuid,
    root_project_id: String,
    owner: String,
}

#[derive(sqlx::FromRow)]
struct GroupTargetRow {
    kb_database_id: Uuid,
    is_inbox_group: bool,
}

/// Insert a secondary Replicant membership inside an active transaction, enforcing
/// same-database, non-inbox group, and project/document edit authorization.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
pub(super) async fn add_replicant_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    group_id: &str,
) -> Result<bool, KbError> {
    if !check_document_edit_tx(tx, user_id, document_id).await? {
        return Err(KbError::NotFound);
    }

    let rec = sqlx::query_as::<_, RecordDbRow>(
        r#"
        SELECT rm.kb_database_id, kb.root_project_id, d.owner
        FROM kb_record_meta rm
        JOIN "Document" d ON d.id = rm.document_id AND d."deletedAt" IS NULL
        JOIN kb_databases kb ON kb.id = rm.kb_database_id AND kb.deleted_at IS NULL
        WHERE rm.document_id = $1
        "#,
    )
    .bind(document_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    .ok_or(KbError::NotFound)?;

    if rec.owner != user_id && !check_project_edit_tx(tx, user_id, &rec.root_project_id).await? {
        return Err(KbError::Unauthorized);
    }

    let target = sqlx::query_as::<_, GroupTargetRow>(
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
    .map_err(anyhow::Error::from)?
    .ok_or(KbError::NotFound)?;

    if !check_project_edit_tx(tx, user_id, group_id).await? {
        return Err(KbError::NotFound);
    }

    if target.is_inbox_group {
        return Err(KbError::BadRequest(
            "cannot replicate a record into an inbox group".into(),
        ));
    }

    if target.kb_database_id != rec.kb_database_id {
        return Err(KbError::BadRequest(
            "replicant target group must belong to the same KB database".into(),
        ));
    }

    if let Ok(doc_uuid) = rox_uuid::string_to_uuid(document_id) {
        refuse_filing_in(tx, &doc_uuid, EntityType::Document, Some(group_id))
            .await
            .map_err(map_sqlx_error)?;
    }

    let res = sqlx::query(
        r#"
        INSERT INTO kb_record_groups (record_id, group_id, database_id, is_primary)
        VALUES ($1, $2, $3, FALSE)
        ON CONFLICT (record_id, group_id) DO NOTHING
        "#,
    )
    .bind(document_id)
    .bind(group_id)
    .bind(rec.kb_database_id)
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    Ok(res.rows_affected() > 0)
}

impl PgKbRepo {
    pub(super) async fn add_replicant_impl(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        team_share::acquire_guard(&mut tx)
            .await
            .map_err(map_sqlx_error)?;

        let _ = add_replicant_tx(&mut tx, user_id, document_id, group_id).await?;
        tx.commit().await.map_err(anyhow::Error::from)?;

        self.get_record(user_id, document_id).await
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn remove_replicant_impl(
        &self,
        user_id: &str,
        document_id: &str,
        group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let mut tx = self.pool.begin().await.map_err(anyhow::Error::from)?;
        if !check_document_edit_tx(&mut tx, user_id, document_id).await? {
            return Err(KbError::NotFound);
        }

        let is_primary: Option<bool> = sqlx::query_scalar(
            r#"
            SELECT is_primary
            FROM kb_record_groups
            WHERE record_id = $1 AND group_id = $2
            "#,
        )
        .bind(document_id)
        .bind(group_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(anyhow::Error::from)?;

        match is_primary {
            Some(true) => {
                return Err(KbError::BadRequest(
                    "cannot remove primary group membership via replicants; move or unfile the record instead"
                        .into(),
                ));
            }
            Some(false) => {
                sqlx::query(
                    r#"
                    DELETE FROM kb_record_groups
                    WHERE record_id = $1 AND group_id = $2 AND is_primary = FALSE
                    "#,
                )
                .bind(document_id)
                .bind(group_id)
                .execute(&mut *tx)
                .await
                .map_err(anyhow::Error::from)?;
            }
            None => return Err(KbError::NotFound),
        }

        tx.commit().await.map_err(anyhow::Error::from)?;
        self.get_record(user_id, document_id).await
    }
}
