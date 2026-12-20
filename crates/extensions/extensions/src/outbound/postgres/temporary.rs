//! Queries of `extension_temporary_enables`.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{PgTx, malformed, parts_in, parts_out, port, to_i64, to_u64};
use crate::domain::models::{
    ActorKind, InstallId, OperationId, PackageId, PortError, ProfileId, UserId,
};
use crate::domain::ports::TemporaryEnable;

struct Row {
    id: Uuid,
    install_id: Uuid,
    profile_id: Uuid,
    package_id: String,
    expires_at: DateTime<Utc>,
    revert_enabled: bool,
    revert_parts: Option<Vec<String>>,
    armed_generation: i64,
    operation_id: Uuid,
    armed_by: String,
    actor_kind: String,
    consent_required: bool,
    created_at: DateTime<Utc>,
    closed_at: Option<DateTime<Utc>>,
}

impl TryFrom<Row> for TemporaryEnable {
    type Error = PortError;

    fn try_from(row: Row) -> Result<Self, PortError> {
        Ok(TemporaryEnable {
            id: row.id,
            install_id: InstallId(row.install_id),
            profile_id: ProfileId(row.profile_id),
            package_id: PackageId::parse(&row.package_id).map_err(|_| malformed("package id"))?,
            expires_at: row.expires_at,
            revert_enabled: row.revert_enabled,
            revert_parts: parts_in(row.revert_parts)?,
            armed_generation: to_u64(row.armed_generation, "armed generation")?,
            operation_id: OperationId(row.operation_id),
            armed_by: UserId::new(row.armed_by),
            actor_kind: ActorKind::parse(&row.actor_kind).ok_or_else(|| malformed("actor kind"))?,
            consent_required: row.consent_required,
            created_at: row.created_at,
            closed_at: row.closed_at,
        })
    }
}

pub(super) async fn open(
    tx: &mut PgTx,
    install_id: InstallId,
) -> Result<Option<TemporaryEnable>, PortError> {
    sqlx::query_as!(
        Row,
        r#"SELECT id, install_id, profile_id, package_id, expires_at, revert_enabled, revert_parts,
                  armed_generation, operation_id, armed_by, actor_kind, consent_required, created_at, closed_at
           FROM extension_temporary_enables
           WHERE install_id = $1 AND closed_at IS NULL"#,
        install_id.0
    )
    .fetch_optional(tx.connection())
    .await
    .map_err(port)?
    .map(TemporaryEnable::try_from)
    .transpose()
}

pub(super) async fn arm(tx: &mut PgTx, row: &TemporaryEnable) -> Result<(), PortError> {
    sqlx::query!(
        r#"UPDATE extension_temporary_enables SET closed_at = $2
           WHERE install_id = $1 AND closed_at IS NULL"#,
        row.install_id.0,
        row.created_at
    )
    .execute(tx.connection())
    .await
    .map_err(port)?;
    let revert_parts = parts_out(&row.revert_parts);
    sqlx::query!(
        r#"INSERT INTO extension_temporary_enables (
               id, install_id, profile_id, package_id, expires_at, revert_enabled, revert_parts,
               armed_generation, operation_id, armed_by, actor_kind, consent_required, created_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)"#,
        row.id,
        row.install_id.0,
        row.profile_id.0,
        row.package_id.as_str(),
        row.expires_at,
        row.revert_enabled,
        revert_parts.as_deref(),
        to_i64(row.armed_generation, "armed generation")?,
        row.operation_id.0,
        row.armed_by.as_str(),
        row.actor_kind.as_str(),
        row.consent_required,
        row.created_at
    )
    .execute(tx.connection())
    .await
    .map_err(port)?;
    Ok(())
}

pub(super) async fn close(tx: &mut PgTx, id: Uuid, at: DateTime<Utc>) -> Result<(), PortError> {
    sqlx::query!(
        r#"UPDATE extension_temporary_enables SET closed_at = $2 WHERE id = $1 AND closed_at IS NULL"#,
        id,
        at
    )
    .execute(tx.connection())
    .await
    .map_err(port)?;
    Ok(())
}

pub(super) async fn due(
    tx: &mut PgTx,
    now: DateTime<Utc>,
    limit: u32,
) -> Result<Vec<TemporaryEnable>, PortError> {
    sqlx::query_as!(
        Row,
        r#"SELECT id, install_id, profile_id, package_id, expires_at, revert_enabled, revert_parts,
                  armed_generation, operation_id, armed_by, actor_kind, consent_required, created_at, closed_at
           FROM extension_temporary_enables
           WHERE closed_at IS NULL AND expires_at <= $1
           ORDER BY expires_at
           LIMIT $2"#,
        now,
        i64::from(limit)
    )
    .fetch_all(tx.connection())
    .await
    .map_err(port)?
    .into_iter()
    .map(TemporaryEnable::try_from)
    .collect()
}

pub(super) async fn claim(
    tx: &mut PgTx,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<TemporaryEnable>, PortError> {
    sqlx::query_as!(
        Row,
        r#"SELECT id, install_id, profile_id, package_id, expires_at, revert_enabled, revert_parts,
                  armed_generation, operation_id, armed_by, actor_kind, consent_required, created_at, closed_at
           FROM extension_temporary_enables
           WHERE id = $1 AND closed_at IS NULL AND expires_at <= $2
           FOR UPDATE SKIP LOCKED"#,
        id,
        now
    )
    .fetch_optional(tx.connection())
    .await
    .map_err(port)?
    .map(TemporaryEnable::try_from)
    .transpose()
}
