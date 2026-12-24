//! Postgres store of the lifecycle: every query on the tables of migration
//! `extensions_lifecycle`.
//!
//! [`PgTx`] is the transaction type of [`LifecycleStore`]. The permission broker
//! and the audit sink (`crate::domain::authority`) implement their ports for it
//! and write grants, consents and audit rows on the same connection, so they
//! commit or roll back with the profile change.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::domain::bot_template::BotOrigin;
use crate::domain::models::{
    ApplyOutcome, DataAudience, DataRow, GrantSnapshot, Install, InstallId, InstallSnapshot,
    InstallState, Operation, OperationId, OperationPhase, PackageId, PartId, Plan, PortError,
    Profile, ProfileId, ProfileOwner, RestartScope, Settings, TeamId, UserId, Version,
};
use crate::domain::ports::{LifecycleStore, TemporaryEnable};

mod authority_ports;
mod bot_origins;
mod safe_mode;
mod temporary;
#[cfg(test)]
mod test;

/// Most installs one profile lists.
const MAX_INSTALLS_PER_PROFILE: i64 = 1000;

/// Errors of the Postgres store.
#[derive(Debug, thiserror::Error)]
pub enum PgLifecycleError {
    /// A query failed.
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    /// A stored value does not parse; the value is not repeated.
    #[error("stored {0} is malformed")]
    Malformed(&'static str),
    /// A plan or outcome failed to serialize or parse.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl From<PgLifecycleError> for PortError {
    fn from(error: PgLifecycleError) -> Self {
        PortError::new(error)
    }
}

fn port(error: sqlx::Error) -> PortError {
    PgLifecycleError::from(error).into()
}

fn malformed(what: &'static str) -> PortError {
    PgLifecycleError::Malformed(what).into()
}

/// An open lifecycle transaction.
pub struct PgTx(Transaction<'static, Postgres>);

impl PgTx {
    /// The connection of the transaction, for adapters of the broker and audit ports.
    pub fn connection(&mut self) -> &mut PgConnection {
        &mut self.0
    }
}

/// Lifecycle storage in RoxDB.
#[derive(Clone)]
pub struct PgLifecycleStore {
    pool: PgPool,
}

impl PgLifecycleStore {
    /// Build the store on a pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn to_u64(value: i64, what: &'static str) -> Result<u64, PortError> {
    u64::try_from(value).map_err(|_| malformed(what))
}

fn to_i64(value: u64, what: &'static str) -> Result<i64, PortError> {
    i64::try_from(value).map_err(|_| malformed(what))
}

fn to_u32(value: i32, what: &'static str) -> Result<u32, PortError> {
    u32::try_from(value).map_err(|_| malformed(what))
}

fn to_i32(value: u32, what: &'static str) -> Result<i32, PortError> {
    i32::try_from(value).map_err(|_| malformed(what))
}

fn parts_in(parts: Option<Vec<String>>) -> Result<Option<BTreeSet<PartId>>, PortError> {
    parts
        .map(|parts| {
            parts
                .iter()
                .map(|part| PartId::parse(part).map_err(|_| malformed("part id")))
                .collect()
        })
        .transpose()
}

fn parts_out(parts: &Option<BTreeSet<PartId>>) -> Option<Vec<String>> {
    parts
        .as_ref()
        .map(|parts| parts.iter().map(|part| part.as_str().to_owned()).collect())
}

fn kind_of(plan: &Plan) -> &'static str {
    match plan.changes.as_slice() {
        [change] => change.kind.as_str(),
        _ => "batch",
    }
}

struct ProfileRow {
    id: Uuid,
    user_id: Option<String>,
    team_id: Option<Uuid>,
    name: String,
    is_default: bool,
    created_by: Option<String>,
    revision: i64,
}

impl TryFrom<ProfileRow> for Profile {
    type Error = PortError;

    fn try_from(row: ProfileRow) -> Result<Self, Self::Error> {
        let owner = match (row.user_id, row.team_id) {
            (Some(user_id), None) => ProfileOwner::Personal {
                user_id: UserId::new(user_id),
            },
            (None, Some(team_id)) => ProfileOwner::Team {
                team_id: TeamId(team_id),
            },
            _ => return Err(malformed("profile owner")),
        };
        Ok(Profile {
            id: ProfileId(row.id),
            owner,
            name: row.name,
            is_default: row.is_default,
            revision: to_u64(row.revision, "profile revision")?,
            created_by: row.created_by.map(UserId::new),
        })
    }
}

struct InstallRow {
    id: Uuid,
    profile_id: Uuid,
    package_id: String,
    state: String,
    enabled: bool,
    enabled_parts: Option<Vec<String>>,
    active_version: String,
    previous_version: Option<String>,
    restart_scope: Option<String>,
    revision: i64,
    generation: i64,
    authority_epoch: i64,
    created_by: Option<String>,
    removed_at: Option<DateTime<Utc>>,
}

impl TryFrom<InstallRow> for Install {
    type Error = PortError;

    fn try_from(row: InstallRow) -> Result<Self, Self::Error> {
        Ok(Install {
            id: InstallId(row.id),
            profile_id: ProfileId(row.profile_id),
            package_id: PackageId::parse(&row.package_id).map_err(|_| malformed("package id"))?,
            state: InstallState::parse(&row.state).ok_or_else(|| malformed("install state"))?,
            enabled: row.enabled,
            enabled_parts: parts_in(row.enabled_parts)?,
            active_version: Version::parse(&row.active_version)
                .map_err(|_| malformed("version"))?,
            previous_version: row
                .previous_version
                .map(|version| Version::parse(&version).map_err(|_| malformed("version")))
                .transpose()?,
            restart_scope: row
                .restart_scope
                .map(|scope| RestartScope::parse(&scope).ok_or_else(|| malformed("restart scope")))
                .transpose()?,
            revision: to_u64(row.revision, "install revision")?,
            generation: to_u64(row.generation, "generation")?,
            authority_epoch: to_u64(row.authority_epoch, "authority epoch")?,
            created_by: row.created_by.map(UserId::new),
            removed_at: row.removed_at,
        })
    }
}

struct OperationRow {
    operation_id: Uuid,
    profile_id: Uuid,
    user_id: String,
    correlation_id: Uuid,
    phase: String,
    plan: Option<serde_json::Value>,
    outcome: Option<serde_json::Value>,
    claimed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    settled_at: Option<DateTime<Utc>>,
}

impl TryFrom<OperationRow> for Operation {
    type Error = PortError;

    fn try_from(row: OperationRow) -> Result<Self, Self::Error> {
        let plan: Plan = serde_json::from_value(row.plan.ok_or_else(|| malformed("plan"))?)
            .map_err(PgLifecycleError::from)?;
        let outcome: Option<ApplyOutcome> = row
            .outcome
            .map(serde_json::from_value)
            .transpose()
            .map_err(PgLifecycleError::from)?;
        Ok(Operation {
            id: OperationId(row.operation_id),
            profile_id: ProfileId(row.profile_id),
            user_id: UserId::new(row.user_id),
            correlation_id: row.correlation_id,
            phase: OperationPhase::parse(&row.phase).ok_or_else(|| malformed("phase"))?,
            plan,
            outcome,
            claimed_at: row.claimed_at,
            created_at: row.created_at,
            settled_at: row.settled_at,
        })
    }
}

/// Columns of one batch of data rows, for `UNNEST`.
#[derive(Default)]
struct DataColumns {
    audiences: Vec<String>,
    user_ids: Vec<Option<String>>,
    keys: Vec<String>,
    values: Vec<serde_json::Value>,
    revisions: Vec<i64>,
}

impl DataColumns {
    fn of(rows: &[DataRow]) -> Result<Self, PortError> {
        let mut columns = Self::default();
        for row in rows {
            let (audience, user_id) = match &row.audience {
                DataAudience::Shared => ("shared", None),
                DataAudience::User { user_id } => ("user", Some(user_id.as_str().to_owned())),
            };
            columns.audiences.push(audience.to_owned());
            columns.user_ids.push(user_id);
            columns.keys.push(row.key.clone());
            columns.values.push(row.value.clone());
            columns
                .revisions
                .push(to_i64(row.revision, "data revision")?);
        }
        Ok(columns)
    }
}

fn data_row(
    audience: &str,
    user_id: Option<String>,
    key: String,
    value: serde_json::Value,
    revision: i64,
) -> Result<DataRow, PortError> {
    let audience = match (audience, user_id) {
        ("shared", None) => DataAudience::Shared,
        ("user", Some(user_id)) => DataAudience::User {
            user_id: UserId::new(user_id),
        },
        _ => return Err(malformed("data audience")),
    };
    Ok(DataRow {
        audience,
        key,
        value,
        revision: to_u64(revision, "data revision")?,
    })
}

impl LifecycleStore for PgLifecycleStore {
    type Tx = PgTx;

    async fn begin(&self) -> Result<PgTx, PortError> {
        let mut tx = self.pool.begin().await.map_err(port)?;
        // Statement timeout of every lifecycle transaction. Requests have a 10 s client
        // budget; one lifecycle transaction must not outlive it.
        sqlx::query!("SET LOCAL statement_timeout = '5s'")
            .execute(&mut *tx)
            .await
            .map_err(port)?;
        Ok(PgTx(tx))
    }

    async fn commit(&self, tx: PgTx) -> Result<(), PortError> {
        tx.0.commit().await.map_err(port)
    }

    #[tracing::instrument(skip_all, fields(profile_id = %profile_id), err)]
    async fn lock_profile(&self, tx: &mut PgTx, profile_id: ProfileId) -> Result<(), PortError> {
        sqlx::query!(
            r#"SELECT pg_advisory_xact_lock(hashtextextended('extension-profile:' || $1::uuid::text, 0))"#,
            profile_id.0,
        )
        .fetch_one(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn profile(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
    ) -> Result<Option<Profile>, PortError> {
        sqlx::query_as!(
            ProfileRow,
            r#"
            SELECT id, user_id, team_id, name, is_default, created_by, revision
            FROM extension_profiles
            WHERE id = $1 AND deleted_at IS NULL
            "#,
            profile_id.0,
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?
        .map(Profile::try_from)
        .transpose()
    }

    async fn default_profile(
        &self,
        tx: &mut PgTx,
        owner: &ProfileOwner,
    ) -> Result<Option<Profile>, PortError> {
        let row = match owner {
            ProfileOwner::Personal { user_id } => {
                sqlx::query_as!(
                    ProfileRow,
                    r#"
                    SELECT id, user_id, team_id, name, is_default, created_by, revision
                    FROM extension_profiles
                    WHERE user_id = $1 AND is_default AND deleted_at IS NULL
                    "#,
                    user_id.as_str(),
                )
                .fetch_optional(tx.connection())
                .await
            }
            ProfileOwner::Team { team_id } => {
                sqlx::query_as!(
                    ProfileRow,
                    r#"
                    SELECT id, user_id, team_id, name, is_default, created_by, revision
                    FROM extension_profiles
                    WHERE team_id = $1 AND is_default AND deleted_at IS NULL
                    "#,
                    team_id.0,
                )
                .fetch_optional(tx.connection())
                .await
            }
        }
        .map_err(port)?;
        row.map(Profile::try_from).transpose()
    }

    async fn insert_profile(&self, tx: &mut PgTx, profile: &Profile) -> Result<Profile, PortError> {
        let (user_id, team_id) = match &profile.owner {
            ProfileOwner::Personal { user_id } => (Some(user_id.as_str()), None),
            ProfileOwner::Team { team_id } => (None, Some(team_id.0)),
        };
        // A concurrent first read may have created the default: keep that one (CS-02).
        let inserted = sqlx::query_scalar!(
            r#"
            INSERT INTO extension_profiles (id, user_id, team_id, name, is_default, created_by, revision)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT DO NOTHING
            RETURNING id
            "#,
            profile.id.0,
            user_id,
            team_id,
            profile.name,
            profile.is_default,
            profile.created_by.as_ref().map(UserId::as_str),
            to_i64(profile.revision, "profile revision")?,
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?;
        match inserted {
            Some(_) => Ok(profile.clone()),
            None => self
                .default_profile(tx, &profile.owner)
                .await?
                .ok_or_else(|| malformed("profile conflict without a default")),
        }
    }

    async fn bump_profile_revision(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
        expected: u64,
    ) -> Result<bool, PortError> {
        let result = sqlx::query!(
            r#"
            UPDATE extension_profiles
            SET revision = revision + 1, updated_at = now()
            WHERE id = $1 AND revision = $2 AND deleted_at IS NULL
            "#,
            profile_id.0,
            to_i64(expected, "profile revision")?,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(result.rows_affected() == 1)
    }

    async fn selected_profile(
        &self,
        tx: &mut PgTx,
        user_id: &UserId,
    ) -> Result<Option<ProfileId>, PortError> {
        let id = sqlx::query_scalar!(
            r#"SELECT profile_id FROM extension_profile_selections WHERE user_id = $1"#,
            user_id.as_str(),
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?;
        Ok(id.map(ProfileId))
    }

    async fn select_profile(
        &self,
        tx: &mut PgTx,
        user_id: &UserId,
        profile_id: ProfileId,
    ) -> Result<(), PortError> {
        sqlx::query!(
            r#"
            INSERT INTO extension_profile_selections (user_id, profile_id)
            VALUES ($1, $2)
            ON CONFLICT (user_id) DO UPDATE SET profile_id = EXCLUDED.profile_id, updated_at = now()
            "#,
            user_id.as_str(),
            profile_id.0,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn live_install(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> Result<Option<Install>, PortError> {
        sqlx::query_as!(
            InstallRow,
            r#"
            SELECT id, profile_id, package_id, state, enabled, enabled_parts, active_version,
                   previous_version, restart_scope, revision, generation, authority_epoch,
                   created_by, removed_at
            FROM extension_installs
            WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL
            "#,
            profile_id.0,
            package_id.as_str(),
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?
        .map(Install::try_from)
        .transpose()
    }

    async fn live_installs(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
    ) -> Result<Vec<Install>, PortError> {
        sqlx::query_as!(
            InstallRow,
            r#"
            SELECT id, profile_id, package_id, state, enabled, enabled_parts, active_version,
                   previous_version, restart_scope, revision, generation, authority_epoch,
                   created_by, removed_at
            FROM extension_installs
            WHERE profile_id = $1 AND removed_at IS NULL
            ORDER BY package_id
            LIMIT $2
            "#,
            profile_id.0,
            MAX_INSTALLS_PER_PROFILE,
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?
        .into_iter()
        .map(Install::try_from)
        .collect()
    }

    async fn insert_install(&self, tx: &mut PgTx, install: &Install) -> Result<(), PortError> {
        let enabled_parts = parts_out(&install.enabled_parts);
        sqlx::query!(
            r#"
            INSERT INTO extension_installs (
                id, profile_id, package_id, state, enabled, enabled_parts, active_version,
                previous_version, restart_scope, revision, generation, authority_epoch,
                created_by, removed_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            "#,
            install.id.0,
            install.profile_id.0,
            install.package_id.as_str(),
            install.state.as_str(),
            install.enabled,
            enabled_parts.as_deref(),
            install.active_version.as_str(),
            install.previous_version.as_ref().map(Version::as_str),
            install.restart_scope.map(RestartScope::as_str),
            to_i64(install.revision, "install revision")?,
            to_i64(install.generation, "generation")?,
            to_i64(install.authority_epoch, "authority epoch")?,
            install.created_by.as_ref().map(UserId::as_str),
            install.removed_at,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn update_install(
        &self,
        tx: &mut PgTx,
        install: &Install,
        expected_revision: u64,
    ) -> Result<bool, PortError> {
        // authority_epoch is the broker's column and is never written here.
        let enabled_parts = parts_out(&install.enabled_parts);
        let result = sqlx::query!(
            r#"
            UPDATE extension_installs
            SET state = $3, enabled = $4, enabled_parts = $5, active_version = $6,
                previous_version = $7, restart_scope = $8, revision = $9, generation = $10,
                removed_at = $11, updated_at = now()
            WHERE id = $1 AND revision = $2
            "#,
            install.id.0,
            to_i64(expected_revision, "install revision")?,
            install.state.as_str(),
            install.enabled,
            enabled_parts.as_deref(),
            install.active_version.as_str(),
            install.previous_version.as_ref().map(Version::as_str),
            install.restart_scope.map(RestartScope::as_str),
            to_i64(install.revision, "install revision")?,
            to_i64(install.generation, "generation")?,
            install.removed_at,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(result.rows_affected() == 1)
    }

    async fn settings(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<Option<Settings>, PortError> {
        let row = sqlx::query!(
            r#"
            SELECT settings, schema_version, revision
            FROM extension_install_settings
            WHERE install_id = $1
            "#,
            install_id.0,
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?;
        row.map(|row| {
            Ok(Settings {
                value: row.settings,
                schema_version: to_u32(row.schema_version, "schema version")?,
                revision: to_u64(row.revision, "settings revision")?,
            })
        })
        .transpose()
    }

    async fn put_settings(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
        settings: &Settings,
        user_id: &UserId,
    ) -> Result<(), PortError> {
        sqlx::query!(
            r#"
            INSERT INTO extension_install_settings (install_id, settings, schema_version, revision, user_id)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (install_id) DO UPDATE
            SET settings = EXCLUDED.settings, schema_version = EXCLUDED.schema_version,
                revision = EXCLUDED.revision, user_id = EXCLUDED.user_id, updated_at = now()
            "#,
            install_id.0,
            settings.value,
            to_i32(settings.schema_version, "schema version")?,
            to_i64(settings.revision, "settings revision")?,
            user_id.as_str(),
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn insert_snapshot(
        &self,
        tx: &mut PgTx,
        snapshot: &InstallSnapshot,
    ) -> Result<(), PortError> {
        let settings = snapshot.settings.as_ref();
        let enabled_parts = parts_out(&snapshot.enabled_parts);
        sqlx::query!(
            r#"
            INSERT INTO extension_install_snapshots (
                id, install_id, operation_id, version, enabled, enabled_parts, settings,
                settings_schema_version, settings_revision, data_version, grants, data_copied,
                created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
            snapshot.id,
            snapshot.install_id.0,
            snapshot.operation_id.0,
            snapshot.version.as_str(),
            snapshot.enabled,
            enabled_parts.as_deref(),
            settings.map(|settings| settings.value.clone()),
            settings
                .map(|settings| to_i32(settings.schema_version, "schema version"))
                .transpose()?,
            settings
                .map(|settings| to_i64(settings.revision, "settings revision"))
                .transpose()?,
            to_i32(snapshot.data_version, "data version")?,
            snapshot.grants.0,
            snapshot.data_copied,
            snapshot.created_at,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn latest_snapshot(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<Option<InstallSnapshot>, PortError> {
        let row = sqlx::query!(
            r#"
            SELECT id, operation_id, version, enabled, enabled_parts, settings,
                   settings_schema_version, settings_revision, data_version, grants, data_copied,
                   created_at
            FROM extension_install_snapshots
            WHERE install_id = $1
            ORDER BY id DESC
            LIMIT 1
            "#,
            install_id.0,
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let settings = match (
            row.settings,
            row.settings_schema_version,
            row.settings_revision,
        ) {
            (Some(value), Some(schema_version), Some(revision)) => Some(Settings {
                value,
                schema_version: to_u32(schema_version, "schema version")?,
                revision: to_u64(revision, "settings revision")?,
            }),
            (None, None, None) => None,
            _ => return Err(malformed("snapshot settings")),
        };
        Ok(Some(InstallSnapshot {
            id: row.id,
            install_id,
            operation_id: OperationId(row.operation_id),
            version: Version::parse(&row.version).map_err(|_| malformed("version"))?,
            enabled: row.enabled,
            enabled_parts: parts_in(row.enabled_parts)?,
            settings,
            data_version: to_u32(row.data_version, "data version")?,
            grants: GrantSnapshot(row.grants),
            data_copied: row.data_copied,
            created_at: row.created_at,
        }))
    }

    async fn data_rows(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> Result<Vec<DataRow>, PortError> {
        // Both reads use the primary key prefix (profile_id, package_id). Package storage
        // bytes are capped per install (contract 8.4), which bounds the rows.
        let shared = sqlx::query!(
            r#"
            SELECT key, value, revision
            FROM extension_shared_data
            WHERE profile_id = $1 AND package_id = $2
            ORDER BY key
            "#,
            profile_id.0,
            package_id.as_str(),
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?;
        let private = sqlx::query!(
            r#"
            SELECT user_id, key, value, revision
            FROM extension_user_data
            WHERE profile_id = $1 AND package_id = $2
            ORDER BY user_id, key
            "#,
            profile_id.0,
            package_id.as_str(),
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?;
        let mut rows = Vec::with_capacity(shared.len() + private.len());
        for row in shared {
            rows.push(data_row("shared", None, row.key, row.value, row.revision)?);
        }
        for row in private {
            rows.push(data_row(
                "user",
                Some(row.user_id),
                row.key,
                row.value,
                row.revision,
            )?);
        }
        Ok(rows)
    }

    async fn replace_data(
        &self,
        tx: &mut PgTx,
        profile_id: ProfileId,
        package_id: &PackageId,
        rows: &[DataRow],
    ) -> Result<(), PortError> {
        let columns = DataColumns::of(rows)?;
        sqlx::query!(
            r#"DELETE FROM extension_shared_data WHERE profile_id = $1 AND package_id = $2"#,
            profile_id.0,
            package_id.as_str(),
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        sqlx::query!(
            r#"DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2"#,
            profile_id.0,
            package_id.as_str(),
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        sqlx::query!(
            r#"
            INSERT INTO extension_shared_data (profile_id, package_id, key, value, revision)
            SELECT $1, $2, rows.key, rows.value, rows.revision
            FROM UNNEST($3::text[], $4::text[], $5::jsonb[], $6::bigint[])
                AS rows(audience, key, value, revision)
            WHERE rows.audience = 'shared'
            "#,
            profile_id.0,
            package_id.as_str(),
            &columns.audiences,
            &columns.keys,
            &columns.values,
            &columns.revisions,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        // A row of a user whose account is gone is dropped: the FK would refuse it.
        sqlx::query!(
            r#"
            INSERT INTO extension_user_data (profile_id, package_id, user_id, key, value, revision)
            SELECT $1, $2, rows.user_id, rows.key, rows.value, rows.revision
            FROM UNNEST($3::text[], $4::text[], $5::text[], $6::jsonb[], $7::bigint[])
                AS rows(audience, user_id, key, value, revision)
            WHERE rows.audience = 'user'
              AND EXISTS (SELECT 1 FROM "User" u WHERE u.id = rows.user_id)
            "#,
            profile_id.0,
            package_id.as_str(),
            &columns.audiences,
            &columns.user_ids as &[Option<String>],
            &columns.keys,
            &columns.values,
            &columns.revisions,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn replace_data_snapshot(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
        rows: &[DataRow],
    ) -> Result<(), PortError> {
        self.delete_data_snapshot(tx, install_id).await?;
        let columns = DataColumns::of(rows)?;
        sqlx::query!(
            r#"
            INSERT INTO extension_data_snapshots (install_id, audience, user_id, key, value, revision)
            SELECT $1, rows.audience, rows.user_id, rows.key, rows.value, rows.revision
            FROM UNNEST($2::text[], $3::text[], $4::text[], $5::jsonb[], $6::bigint[])
                AS rows(audience, user_id, key, value, revision)
            "#,
            install_id.0,
            &columns.audiences,
            &columns.user_ids as &[Option<String>],
            &columns.keys,
            &columns.values,
            &columns.revisions,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn data_snapshot(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<Vec<DataRow>, PortError> {
        sqlx::query!(
            r#"
            SELECT audience, user_id, key, value, revision
            FROM extension_data_snapshots
            WHERE install_id = $1
            ORDER BY audience, user_id, key
            "#,
            install_id.0,
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?
        .into_iter()
        .map(|row| data_row(&row.audience, row.user_id, row.key, row.value, row.revision))
        .collect()
    }

    async fn delete_data_snapshot(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<(), PortError> {
        sqlx::query!(
            r#"DELETE FROM extension_data_snapshots WHERE install_id = $1"#,
            install_id.0,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn insert_operation(
        &self,
        tx: &mut PgTx,
        operation: &Operation,
    ) -> Result<(), PortError> {
        let plan = serde_json::to_value(&operation.plan).map_err(PgLifecycleError::from)?;
        let outcome = operation
            .outcome
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(PgLifecycleError::from)?;
        sqlx::query!(
            r#"
            INSERT INTO extension_operations (
                operation_id, profile_id, user_id, correlation_id, kind, phase, plan, plan_digest,
                profile_revision, catalog_sequence, expires_at, outcome, error_code, claimed_at,
                created_at, settled_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            "#,
            operation.id.0,
            operation.profile_id.0,
            operation.user_id.as_str(),
            operation.correlation_id,
            kind_of(&operation.plan),
            operation.phase.as_str(),
            plan,
            operation.plan.digest.as_str(),
            to_i64(operation.plan.profile_revision, "profile revision")?,
            to_i64(operation.plan.catalog_sequence, "catalog sequence")?,
            operation.plan.expires_at,
            outcome,
            operation
                .outcome
                .as_ref()
                .and_then(|outcome| outcome.code)
                .map(|code| code.as_str()),
            operation.claimed_at,
            operation.created_at,
            operation.settled_at,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn operation(
        &self,
        tx: &mut PgTx,
        operation_id: OperationId,
    ) -> Result<Option<Operation>, PortError> {
        sqlx::query_as!(
            OperationRow,
            r#"
            SELECT operation_id, profile_id, user_id, correlation_id, phase, plan, outcome,
                   claimed_at, created_at, settled_at
            FROM extension_operations
            WHERE operation_id = $1
            FOR UPDATE
            "#,
            operation_id.0,
        )
        .fetch_optional(tx.connection())
        .await
        .map_err(port)?
        .map(Operation::try_from)
        .transpose()
    }

    async fn update_operation(
        &self,
        tx: &mut PgTx,
        operation: &Operation,
    ) -> Result<(), PortError> {
        let outcome = operation
            .outcome
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(PgLifecycleError::from)?;
        sqlx::query!(
            r#"
            UPDATE extension_operations
            SET phase = $2, outcome = $3, error_code = $4, claimed_at = $5, settled_at = $6
            WHERE operation_id = $1
            "#,
            operation.id.0,
            operation.phase.as_str(),
            outcome,
            operation
                .outcome
                .as_ref()
                .and_then(|outcome| outcome.code)
                .map(|code| code.as_str()),
            operation.claimed_at,
            operation.settled_at,
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }

    async fn stale_confirmed(
        &self,
        tx: &mut PgTx,
        claimed_before: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<Operation>, PortError> {
        sqlx::query_as!(
            OperationRow,
            r#"
            SELECT operation_id, profile_id, user_id, correlation_id, phase, plan, outcome,
                   claimed_at, created_at, settled_at
            FROM extension_operations
            WHERE phase = 'confirmed' AND claimed_at < $1
            ORDER BY claimed_at
            LIMIT $2
            FOR UPDATE SKIP LOCKED
            "#,
            claimed_before,
            i64::from(limit),
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?
        .into_iter()
        .map(Operation::try_from)
        .collect()
    }

    async fn open_temporary(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<Option<TemporaryEnable>, PortError> {
        temporary::open(tx, install_id).await
    }

    async fn arm_temporary(&self, tx: &mut PgTx, row: &TemporaryEnable) -> Result<(), PortError> {
        temporary::arm(tx, row).await
    }

    async fn close_temporary(
        &self,
        tx: &mut PgTx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        temporary::close(tx, id, at).await
    }

    async fn due_temporary(
        &self,
        tx: &mut PgTx,
        now: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<TemporaryEnable>, PortError> {
        temporary::due(tx, now, limit).await
    }

    async fn claim_temporary(
        &self,
        tx: &mut PgTx,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<TemporaryEnable>, PortError> {
        temporary::claim(tx, id, now).await
    }

    async fn insert_bot_origin(&self, tx: &mut PgTx, origin: &BotOrigin) -> Result<(), PortError> {
        bot_origins::insert(tx, origin).await
    }

    async fn bot_origins(
        &self,
        tx: &mut PgTx,
        user_id: &UserId,
    ) -> Result<Vec<BotOrigin>, PortError> {
        bot_origins::of_user(tx, user_id).await
    }

    #[tracing::instrument(skip_all, err)]
    async fn lock_bot_installs(&self, tx: &mut PgTx, user_id: &UserId) -> Result<(), PortError> {
        bot_origins::lock_installs(tx, user_id).await
    }

    async fn bot_origin(
        &self,
        tx: &mut PgTx,
        user_id: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotOrigin>, PortError> {
        bot_origins::lock(tx, user_id, bot_id).await
    }

    async fn update_bot_origin(&self, tx: &mut PgTx, origin: &BotOrigin) -> Result<(), PortError> {
        bot_origins::update(tx, origin).await
    }

    async fn delete_bot_origin(&self, tx: &mut PgTx, bot_id: Uuid) -> Result<(), PortError> {
        bot_origins::delete(tx, bot_id).await
    }
}
