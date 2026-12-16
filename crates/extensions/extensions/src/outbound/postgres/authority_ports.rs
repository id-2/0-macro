//! The authority module's ports that the lifecycle owns (`crate::domain::authority::ports::{EffectiveInstalls,
//! ProfileAccess, PlanReader}`), over the lifecycle tables, and the data-removal queries of `delete_data` and the
//! plan retention sweep.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;

use super::{PgLifecycleStore, PgTx};
use crate::domain::authority::ids::{InstallId, OperationId, PackageId, ProfileId, TeamId};
use crate::domain::authority::model::{
    AuthorityError, InstallView, PlanForConsent, planned_grants,
};
use crate::domain::authority::ports::{EffectiveInstalls, PlanReader, ProfileAccess};
use crate::domain::models::{
    DeletedRows, PackageId as LifecyclePackageId, PortError, ProfileAccess as Access,
    ProfileId as LifecycleProfileId, ProfileOwner, TeamId as LifecycleTeamId, UserId,
};
use crate::domain::ports::PackageDataStore;
use crate::outbound::authority_pg::profile_access_in;

fn unavailable(error: sqlx::Error) -> AuthorityError {
    tracing::warn!(?error, "extension lifecycle read for the authority failed");
    AuthorityError::HostUnavailable
}

/// One install row as the authority reads it.
struct InstallRead {
    id: uuid::Uuid,
    profile_id: uuid::Uuid,
    package_id: String,
    active_version: String,
    owner_user: Option<String>,
    team_id: Option<uuid::Uuid>,
    enabled: bool,
    removed: bool,
    authority_epoch: i64,
    expires_at: Option<DateTime<Utc>>,
}

impl TryFrom<InstallRead> for InstallView {
    type Error = AuthorityError;

    fn try_from(row: InstallRead) -> Result<Self, Self::Error> {
        let owner_user = row
            .owner_user
            .map(|user| RoxUserIdStr::try_from(user).map_err(|_| AuthorityError::HostUnavailable))
            .transpose()?;
        Ok(InstallView {
            id: InstallId(row.id),
            profile: ProfileId(row.profile_id),
            package: PackageId::parse(&row.package_id)
                .map_err(|_| AuthorityError::HostUnavailable)?,
            version: row.active_version,
            owner_user,
            team: row.team_id.map(TeamId),
            enabled: row.enabled,
            removed: row.removed,
            authority_epoch: row.authority_epoch,
            expires_at: row.expires_at,
        })
    }
}

#[async_trait]
impl EffectiveInstalls for PgLifecycleStore {
    async fn effective_install(
        &self,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<InstallView>, AuthorityError> {
        let user_text: &str = user.as_ref();
        // Team profile installs first, then the selected personal profile (the default when none is selected).
        let row = sqlx::query_as!(
            InstallRead,
            r#"SELECT i.id, i.profile_id, i.package_id, i.active_version, p.user_id AS owner_user,
                      p.team_id, i.enabled, (i.removed_at IS NOT NULL) AS "removed!", i.authority_epoch,
                      (SELECT t.expires_at FROM extension_temporary_enables t
                       WHERE t.install_id = i.id AND t.closed_at IS NULL
                         AND t.armed_generation = i.generation) AS expires_at
               FROM extension_installs i
               JOIN extension_profiles p ON p.id = i.profile_id
               WHERE i.package_id = $2 AND i.removed_at IS NULL AND p.deleted_at IS NULL
                 AND NOT EXISTS (SELECT 1 FROM extension_safe_mode s WHERE s.user_id = $1)
                 AND (p.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1)
                      OR p.id = COALESCE(
                          (SELECT profile_id FROM extension_profile_selections WHERE user_id = $1),
                          (SELECT id FROM extension_profiles
                           WHERE user_id = $1 AND is_default AND deleted_at IS NULL)))
               ORDER BY (p.team_id IS NOT NULL) DESC, i.created_at
               LIMIT 1"#,
            user_text,
            package.as_str()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        row.map(InstallView::try_from).transpose()
    }

    async fn install(&self, id: InstallId) -> Result<Option<InstallView>, AuthorityError> {
        let row = sqlx::query_as!(
            InstallRead,
            r#"SELECT i.id, i.profile_id, i.package_id, i.active_version, p.user_id AS owner_user,
                      p.team_id, i.enabled, (i.removed_at IS NOT NULL) AS "removed!", i.authority_epoch,
                      (SELECT t.expires_at FROM extension_temporary_enables t
                       WHERE t.install_id = i.id AND t.closed_at IS NULL
                         AND t.armed_generation = i.generation) AS expires_at
               FROM extension_installs i
               JOIN extension_profiles p ON p.id = i.profile_id
               WHERE i.id = $1"#,
            id.0
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        row.map(InstallView::try_from).transpose()
    }

    async fn in_safe_mode(&self, user: &RoxUserIdStr<'_>) -> Result<bool, AuthorityError> {
        let user_text: &str = user.as_ref();
        sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM extension_safe_mode WHERE user_id = $1) AS "held!""#,
            user_text
        )
        .fetch_one(&self.pool)
        .await
        .map_err(unavailable)
    }
}

#[async_trait]
impl ProfileAccess for PgLifecycleStore {
    async fn can_manage(
        &self,
        user: &RoxUserIdStr<'_>,
        profile: ProfileId,
    ) -> Result<bool, AuthorityError> {
        let row = sqlx::query!(
            r#"SELECT user_id, team_id FROM extension_profiles WHERE id = $1 AND deleted_at IS NULL"#,
            profile.0
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        let Some(row) = row else {
            return Ok(false);
        };
        let owner = match (row.user_id, row.team_id) {
            (Some(user_id), None) => ProfileOwner::Personal {
                user_id: UserId::new(user_id),
            },
            (None, Some(team_id)) => ProfileOwner::Team {
                team_id: LifecycleTeamId(team_id),
            },
            _ => return Err(AuthorityError::HostUnavailable),
        };
        let mut conn = self.pool.acquire().await.map_err(unavailable)?;
        let access = profile_access_in(&mut conn, user.as_ref(), &owner)
            .await
            .map_err(unavailable)?;
        Ok(access == Access::Manage)
    }

    async fn is_team_admin(
        &self,
        user: &RoxUserIdStr<'_>,
        team: TeamId,
    ) -> Result<bool, AuthorityError> {
        let user_text: &str = user.as_ref();
        let admin = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM team_user
                   WHERE user_id = $1 AND team_id = $2 AND team_role::text IN ('admin', 'owner')
               ) AS "admin!""#,
            user_text,
            team.0
        )
        .fetch_one(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(admin)
    }
}

#[async_trait]
impl PlanReader for PgLifecycleStore {
    async fn plan(&self, operation: OperationId) -> Result<Option<PlanForConsent>, AuthorityError> {
        let row = sqlx::query!(
            r#"SELECT o.plan, o.plan_digest, o.expires_at, p.team_id
               FROM extension_operations o
               JOIN extension_profiles p ON p.id = o.profile_id
               WHERE o.operation_id = $1 AND o.phase = 'planned' AND p.deleted_at IS NULL"#,
            operation.0
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let plan: crate::domain::models::Plan = row
            .plan
            .and_then(|value| serde_json::from_value(value).ok())
            .ok_or(AuthorityError::HostUnavailable)?;
        if plan.digest.as_str() != row.plan_digest || plan.recompute_digest() != plan.digest {
            return Err(AuthorityError::HostUnavailable);
        }
        let grants = planned_grants(&plan)?;
        // The consent route speaks for one package: the first change's, or the one package with grants. A plan
        // that adds grants to two packages records only the first package's set, so its redemption refuses.
        let package = grants
            .first()
            .map(|grant| grant.package_id.clone())
            .or_else(|| plan.changes.first().map(|change| change.package_id.clone()))
            .ok_or(AuthorityError::NotFound)?;
        Ok(Some(PlanForConsent {
            operation,
            digest: plan.digest.clone(),
            profile: plan.profile_id,
            team: row.team_id.map(TeamId),
            grants: grants
                .into_iter()
                .filter(|grant| grant.package_id == package)
                .map(|grant| grant.grant)
                .collect(),
            package,
            expires_at: row.expires_at,
        }))
    }
}

impl PackageDataStore for PgLifecycleStore {
    async fn delete_package_data(
        &self,
        tx: &mut PgTx,
        profile_id: LifecycleProfileId,
        package_id: &LifecyclePackageId,
    ) -> Result<DeletedRows, PortError> {
        let conn = tx.connection();
        let shared = sqlx::query!(
            r#"DELETE FROM extension_shared_data WHERE profile_id = $1 AND package_id = $2"#,
            profile_id.0,
            package_id.as_str()
        )
        .execute(&mut *conn)
        .await
        .map_err(PortError::new)?
        .rows_affected();
        let user = sqlx::query!(
            r#"DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2"#,
            profile_id.0,
            package_id.as_str()
        )
        .execute(&mut *conn)
        .await
        .map_err(PortError::new)?
        .rows_affected();
        let data_snapshots = sqlx::query!(
            r#"DELETE FROM extension_data_snapshots WHERE install_id IN (
                   SELECT id FROM extension_installs WHERE profile_id = $1 AND package_id = $2)"#,
            profile_id.0,
            package_id.as_str()
        )
        .execute(&mut *conn)
        .await
        .map_err(PortError::new)?
        .rows_affected();
        let install_snapshots = sqlx::query!(
            r#"DELETE FROM extension_install_snapshots WHERE install_id IN (
                   SELECT id FROM extension_installs WHERE profile_id = $1 AND package_id = $2)"#,
            profile_id.0,
            package_id.as_str()
        )
        .execute(&mut *conn)
        .await
        .map_err(PortError::new)?
        .rows_affected();
        Ok(DeletedRows {
            shared,
            user,
            snapshot: data_snapshots + install_snapshots,
        })
    }

    async fn purge_operations(
        &self,
        planned_expired_before: DateTime<Utc>,
        settled_before: DateTime<Utc>,
        limit: u32,
    ) -> Result<u64, PortError> {
        let mut tx = self.pool.begin().await.map_err(PortError::new)?;
        let ids = sqlx::query_scalar!(
            r#"DELETE FROM extension_operations WHERE operation_id IN (
                   SELECT operation_id FROM extension_operations
                   WHERE (phase = 'planned' AND expires_at < $1)
                      OR (phase IN ('committed', 'refused', 'restored', 'restore_failed', 'cancelled')
                          AND settled_at < $2)
                   ORDER BY created_at
                   LIMIT $3
                   FOR UPDATE SKIP LOCKED)
               RETURNING operation_id"#,
            planned_expired_before,
            settled_before,
            i64::from(limit)
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(PortError::new)?;
        sqlx::query!(
            r#"DELETE FROM extension_consents WHERE operation_id = ANY($1)"#,
            &ids
        )
        .execute(&mut *tx)
        .await
        .map_err(PortError::new)?;
        tx.commit().await.map_err(PortError::new)?;
        Ok(u64::try_from(ids.len()).unwrap_or(u64::MAX))
    }
}
