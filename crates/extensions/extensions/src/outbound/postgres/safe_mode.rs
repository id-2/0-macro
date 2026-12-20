//! Queries of `extension_safe_mode`.

use chrono::{DateTime, Utc};

use super::{PgLifecycleStore, malformed, port};
use crate::domain::models::{ActorKind, PortError, UserId};
use crate::domain::safe_mode::{SafeModeReason, SafeModeRecord, SafeModeStore};

struct Row {
    user_id: String,
    reason: String,
    device_id: Option<String>,
    suspects: Vec<String>,
    entered_by: String,
    entered_at: DateTime<Utc>,
}

impl TryFrom<Row> for SafeModeRecord {
    type Error = PortError;

    fn try_from(row: Row) -> Result<Self, PortError> {
        Ok(SafeModeRecord {
            user_id: UserId::new(row.user_id),
            reason: SafeModeReason::parse(&row.reason)
                .ok_or_else(|| malformed("safe mode reason"))?,
            device_id: row.device_id,
            suspects: row.suspects,
            entered_by: ActorKind::parse(&row.entered_by).ok_or_else(|| malformed("actor kind"))?,
            entered_at: row.entered_at,
        })
    }
}

impl SafeModeStore for PgLifecycleStore {
    async fn active(&self, user: &UserId) -> Result<Option<SafeModeRecord>, PortError> {
        sqlx::query_as!(
            Row,
            r#"SELECT user_id, reason, device_id, suspects, entered_by, entered_at
               FROM extension_safe_mode WHERE user_id = $1"#,
            user.as_str()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(port)?
        .map(SafeModeRecord::try_from)
        .transpose()
    }

    async fn put(&self, record: &SafeModeRecord) -> Result<(), PortError> {
        sqlx::query!(
            r#"INSERT INTO extension_safe_mode (user_id, reason, device_id, suspects, entered_by, entered_at)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (user_id) DO UPDATE SET suspects = EXCLUDED.suspects"#,
            record.user_id.as_str(),
            record.reason.as_str(),
            record.device_id.as_deref(),
            &record.suspects,
            record.entered_by.as_str(),
            record.entered_at
        )
        .execute(&self.pool)
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn clear(&self, user: &UserId) -> Result<bool, PortError> {
        let done = sqlx::query!(
            "DELETE FROM extension_safe_mode WHERE user_id = $1",
            user.as_str()
        )
        .execute(&self.pool)
        .await
        .map_err(port)?;
        Ok(done.rows_affected() > 0)
    }
}
