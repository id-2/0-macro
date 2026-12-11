//! Lease registry in Postgres. Every update is addressed by lease id and the state it expects.

use super::store::{PgAuthority, corrupt, unavailable};
use crate::domain::authority::capability::Capability;
use crate::domain::authority::ids::{
    InstallId, LeaseId, OperationId, PackageId, ProfileId, TeamId,
};
use crate::domain::authority::lease::{LeaseLimits, LeaseOrigin, LeaseRow, LeaseState, StopReason};
use crate::domain::authority::model::AuthorityError;
use crate::domain::authority::ports::LeaseStore;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use harness_id::HarnessId;
use macro_user_id::user_id::MacroUserIdStr;
use sqlx::types::Json;
use uuid::Uuid;

/// Rows deleted per retention statement, so one sweep never holds a long lock.
const PURGE_BATCH: i64 = 1000;

struct LeaseRecord {
    id: Uuid,
    operation_id: Uuid,
    install_id: Uuid,
    package_id: String,
    package_version: String,
    profile_id: Uuid,
    user_id: String,
    team_id: Option<Uuid>,
    origin: Json<LeaseOrigin>,
    machine_id: Uuid,
    resource_kind: String,
    resource_key: String,
    capability: String,
    exclusive: bool,
    instance_hash: Vec<u8>,
    authority_epoch: i64,
    state: String,
    stop_reason: Option<String>,
    cleanup: serde_json::Value,
    expires_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

impl TryFrom<LeaseRecord> for LeaseRow {
    type Error = AuthorityError;

    fn try_from(record: LeaseRecord) -> Result<Self, Self::Error> {
        let stop_reason = match record.stop_reason {
            None => None,
            Some(value) => Some(StopReason::parse(&value).ok_or_else(|| corrupt("stop_reason"))?),
        };
        Ok(LeaseRow {
            id: LeaseId(record.id),
            operation: OperationId(record.operation_id),
            install: InstallId(record.install_id),
            package: PackageId::parse(&record.package_id)
                .map_err(|_| AuthorityError::HostUnavailable)?,
            package_version: record.package_version,
            profile: ProfileId(record.profile_id),
            user: MacroUserIdStr::try_from(record.user_id).map_err(|_| corrupt("user_id"))?,
            team: record.team_id.map(TeamId),
            origin: record.origin.0,
            machine: HarnessId::new_from_uuid(record.machine_id),
            resource_kind: record.resource_kind,
            resource_key: record.resource_key,
            capability: Capability::parse(&record.capability)
                .ok_or_else(|| corrupt("capability"))?,
            exclusive: record.exclusive,
            instance_hash: record
                .instance_hash
                .try_into()
                .map_err(|_| corrupt("instance_hash"))?,
            authority_epoch: record.authority_epoch,
            state: LeaseState::parse(&record.state).ok_or_else(|| corrupt("state"))?,
            stop_reason,
            cleanup: record.cleanup,
            expires_at: record.expires_at,
            created_at: record.created_at,
        })
    }
}

#[async_trait]
impl LeaseStore for PgAuthority {
    #[tracing::instrument(skip_all, fields(operation = %row.operation.0, resource_key = %row.resource_key), err)]
    async fn create_intent(
        &self,
        row: LeaseRow,
        limits: LeaseLimits,
    ) -> Result<LeaseRow, AuthorityError> {
        let mut tx = self.pool.begin().await.map_err(unavailable)?;

        // Serialize creates of one install so the live-lease count and the insert are one decision.
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended('extension_leases:' || $1::text, 0))",
            row.install.0.to_string()
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;

        let existing = sqlx::query_as!(
            LeaseRecord,
            r#"SELECT id, operation_id, install_id, package_id, package_version, profile_id, user_id, team_id,
                      origin AS "origin: Json<LeaseOrigin>", machine_id, resource_kind, resource_key, capability,
                      exclusive, instance_hash, authority_epoch, state, stop_reason, cleanup, expires_at, created_at
               FROM extension_leases WHERE operation_id = $1"#,
            row.operation.0
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?;
        if let Some(existing) = existing {
            return LeaseRow::try_from(existing);
        }

        let live = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM extension_leases
               WHERE install_id = $1 AND state NOT IN ('released', 'expired', 'failed')"#,
            row.install.0
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        if live >= limits.live_per_install {
            return Err(AuthorityError::QuotaExceeded);
        }

        let user_text: &str = row.user.as_ref();
        // The partial unique index on (machine_id, resource_key) decides between two threads. The loser inserts
        // nothing and learns only whether the holder is the same user.
        let inserted = sqlx::query!(
            r#"INSERT INTO extension_leases
               (id, operation_id, install_id, package_id, package_version, profile_id, user_id, team_id, origin,
                machine_id, resource_kind, resource_key, capability, exclusive, instance_hash, authority_epoch,
                state, cleanup, expires_at, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, 'intent', $17, $18,
                       $19, $19)
               ON CONFLICT DO NOTHING"#,
            row.id.0,
            row.operation.0,
            row.install.0,
            row.package.as_str(),
            row.package_version,
            row.profile.0,
            user_text,
            row.team.map(|team| team.0),
            Json(&row.origin) as _,
            row.machine.as_uuid(),
            row.resource_kind,
            row.resource_key,
            row.capability.as_str(),
            row.exclusive,
            row.instance_hash.as_slice(),
            row.authority_epoch,
            row.cleanup,
            row.expires_at,
            row.created_at
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;

        if inserted.rows_affected() == 0 {
            let holder = sqlx::query_scalar!(
                r#"SELECT user_id FROM extension_leases
                   WHERE machine_id = $1 AND resource_key = $2 AND state NOT IN ('released', 'expired', 'failed')"#,
                row.machine.as_uuid(),
                row.resource_key
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(unavailable)?;
            return match holder {
                Some(holder) => Err(AuthorityError::ResourceBusy {
                    owner_is_you: holder == user_text,
                }),
                // The conflict was on operation_id from a concurrent commit; the caller retries and reads it.
                None => Err(AuthorityError::HostUnavailable),
            };
        }

        tx.commit().await.map_err(unavailable)?;
        Ok(row)
    }

    async fn get(&self, id: LeaseId) -> Result<Option<LeaseRow>, AuthorityError> {
        let record = sqlx::query_as!(
            LeaseRecord,
            r#"SELECT id, operation_id, install_id, package_id, package_version, profile_id, user_id, team_id,
                      origin AS "origin: Json<LeaseOrigin>", machine_id, resource_kind, resource_key, capability,
                      exclusive, instance_hash, authority_epoch, state, stop_reason, cleanup, expires_at, created_at
               FROM extension_leases WHERE id = $1"#,
            id.0
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        record.map(LeaseRow::try_from).transpose()
    }

    #[tracing::instrument(skip_all, fields(lease = %id.0, from = from.as_str(), to = to.as_str()), err)]
    async fn advance(
        &self,
        id: LeaseId,
        from: LeaseState,
        to: LeaseState,
        reason: Option<StopReason>,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError> {
        let terminal_at = to.is_terminal().then_some(at);
        let updated = sqlx::query!(
            r#"UPDATE extension_leases
               SET state = $3, stop_reason = COALESCE($4, stop_reason), updated_at = $5, terminal_at = $6
               WHERE id = $1 AND state = $2"#,
            id.0,
            from.as_str(),
            to.as_str(),
            reason.map(StopReason::as_str),
            at,
            terminal_at
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(updated.rows_affected() == 1)
    }

    async fn due(&self, now: DateTime<Utc>, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError> {
        let records = sqlx::query_as!(
            LeaseRecord,
            r#"SELECT id, operation_id, install_id, package_id, package_version, profile_id, user_id, team_id,
                      origin AS "origin: Json<LeaseOrigin>", machine_id, resource_kind, resource_key, capability,
                      exclusive, instance_hash, authority_epoch, state, stop_reason, cleanup, expires_at, created_at
               FROM extension_leases
               WHERE expires_at <= $1 AND state IN ('intent', 'applying', 'unverified', 'active', 'unknown')
               ORDER BY expires_at
               LIMIT $2"#,
            now,
            limit
        )
        .fetch_all(&self.pool)
        .await
        .map_err(unavailable)?;
        records.into_iter().map(LeaseRow::try_from).collect()
    }

    async fn stopping(&self, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError> {
        let records = sqlx::query_as!(
            LeaseRecord,
            r#"SELECT id, operation_id, install_id, package_id, package_version, profile_id, user_id, team_id,
                      origin AS "origin: Json<LeaseOrigin>", machine_id, resource_kind, resource_key, capability,
                      exclusive, instance_hash, authority_epoch, state, stop_reason, cleanup, expires_at, created_at
               FROM extension_leases
               WHERE state IN ('stopping', 'cleanup_due')
               ORDER BY updated_at
               LIMIT $1"#,
            limit
        )
        .fetch_all(&self.pool)
        .await
        .map_err(unavailable)?;
        records.into_iter().map(LeaseRow::try_from).collect()
    }

    #[tracing::instrument(skip_all, fields(install = %install.0), err)]
    async fn stop_install(
        &self,
        install: InstallId,
        reason: StopReason,
        at: DateTime<Utc>,
    ) -> Result<Vec<LeaseId>, AuthorityError> {
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        // An intent never left the host: it is released. Every other live lease stops.
        sqlx::query!(
            r#"UPDATE extension_leases SET state = 'released', stop_reason = $2, updated_at = $3, terminal_at = $3
               WHERE install_id = $1 AND state = 'intent'"#,
            install.0,
            reason.as_str(),
            at
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        let stopping = sqlx::query_scalar!(
            r#"UPDATE extension_leases SET state = 'stopping', stop_reason = $2, updated_at = $3
               WHERE install_id = $1 AND state IN ('applying', 'unverified', 'active', 'unknown')
               RETURNING id"#,
            install.0,
            reason.as_str(),
            at
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(stopping.into_iter().map(LeaseId).collect())
    }

    async fn purge_terminal(&self, before: DateTime<Utc>) -> Result<u64, AuthorityError> {
        let deleted = sqlx::query!(
            r#"DELETE FROM extension_leases
               WHERE id IN (
                   SELECT id FROM extension_leases WHERE terminal_at < $1 ORDER BY terminal_at LIMIT $2
               )"#,
            before,
            PURGE_BATCH
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(deleted.rows_affected())
    }
}
