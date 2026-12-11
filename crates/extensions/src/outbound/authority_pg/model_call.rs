//! Postgres persistence for 24-hour `model.complete` deduplication (`extension_model_call_dedup`, C3).

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::store::{PgAuthority, unavailable};
use crate::domain::authority::ids::InstallId;
use crate::domain::authority::model::AuthorityError;
use crate::domain::authority::model_call::{CachedModelResponse, ModelCallDedupStore};

#[async_trait]
impl ModelCallDedupStore for PgAuthority {
    async fn get_unexpired(
        &self,
        install: InstallId,
        key: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<CachedModelResponse>, AuthorityError> {
        let row = sqlx::query!(
            r#"SELECT response_text, response_bytes
               FROM extension_model_call_dedup
               WHERE install_id = $1 AND idempotency_key = $2 AND expires_at > $3"#,
            install.0,
            key,
            now
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(row.map(|row| CachedModelResponse {
            text: row.response_text,
            bytes: usize::try_from(row.response_bytes).unwrap_or(0),
        }))
    }

    async fn record(
        &self,
        install: InstallId,
        key: &str,
        response: &CachedModelResponse,
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AuthorityError> {
        let bytes = i32::try_from(response.bytes).map_err(|_| AuthorityError::QuotaExceeded)?;
        sqlx::query!(
            r#"INSERT INTO extension_model_call_dedup
               (install_id, idempotency_key, response_text, response_bytes, created_at, expires_at)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (install_id, idempotency_key)
               DO UPDATE SET response_text = EXCLUDED.response_text,
                             response_bytes = EXCLUDED.response_bytes,
                             created_at = EXCLUDED.created_at,
                             expires_at = EXCLUDED.expires_at
               WHERE extension_model_call_dedup.expires_at <= $5"#,
            install.0,
            key,
            response.text,
            bytes,
            now,
            expires_at
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(())
    }

    async fn purge_expired(&self, now: DateTime<Utc>) -> Result<u64, AuthorityError> {
        let deleted = sqlx::query!(
            r#"DELETE FROM extension_model_call_dedup WHERE expires_at <= $1"#,
            now
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(deleted.rows_affected())
    }
}
