//! PostgreSQL implementation of [`StorageUsageRepo`].

use documents_core::storage_usage::{StorageUsageRepo, StoredVersion};
use sqlx::PgPool;

/// Stored upload sizes in RoxDB. Triggers on `document_storage_usage` keep
/// `storage_accounts.used_bytes` in step with its rows.
#[derive(Clone)]
pub struct PgStorageUsageRepo {
    pool: PgPool,
}

impl PgStorageUsageRepo {
    /// Build the repository over the primary pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl StorageUsageRepo for PgStorageUsageRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(skip(self), err)]
    async fn record_stored_version(
        &self,
        document_id: &str,
        version: StoredVersion,
        size_bytes: i64,
    ) -> Result<bool, Self::Err> {
        // `storage_object_providers` documents went through the upload
        // reservation, which has already counted them.
        let recorded = sqlx::query!(
            r#"
            INSERT INTO document_storage_usage
                (document_id, version_kind, version_id, account_id, size_bytes)
            SELECT d.id, $2, $3, l.account_id, $4
            FROM "Document" d
            JOIN account_user_links l ON l.user_profile_id = d.owner
            WHERE d.id = $1
              AND NOT EXISTS (
                  SELECT 1 FROM storage_object_providers p WHERE p.object_id = d.id
              )
            ON CONFLICT (document_id, version_kind, version_id)
            DO UPDATE SET size_bytes = EXCLUDED.size_bytes
            WHERE document_storage_usage.size_bytes <> EXCLUDED.size_bytes
            "#,
            document_id,
            version.kind(),
            version.id(),
            size_bytes,
        )
        .execute(&self.pool)
        .await?;
        Ok(recorded.rows_affected() > 0)
    }
}
