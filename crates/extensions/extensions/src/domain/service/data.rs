//! `delete_data` and the plan retention sweep.
//!
//! `delete_data` is uninstall with data removal for the key `(profile_id, package_id)`: the live install, if any,
//! becomes a tombstone with its grants revoked, then the package data and the snapshots of that package in the
//! profile are deleted, in one transaction under the profile lock. Documents, sessions and layout are not
//! extension rows and are never touched. Only a person in a signed-in session may delete data.

use chrono::{DateTime, Duration, Utc};

use super::{ExtensionLifecycle, entry};
use crate::domain::models::{
    Actor, ActorKind, AuditAction, AuditDecision, DataRemoval, ErrorCode, InstallState,
    LifecycleError, OperationId, PackageId, ProfileAccess, ProfileId, RESULT_OK,
};
use crate::domain::ports::{
    AuditSink, Catalog, Clock, PackageDataStore, PermissionBroker, ReleaseHost,
};

/// Days an expired, never applied plan is kept before the sweep deletes it.
pub const EXPIRED_PLAN_RETENTION_DAYS: i64 = 1;

/// Days a settled operation is kept before the sweep deletes it (migration: plans are cleared 90 days after
/// settling).
pub const SETTLED_OPERATION_RETENTION_DAYS: i64 = 90;

/// Most operation rows one sweep deletes.
pub const PURGE_BATCH: u32 = 500;

impl<Store, Cat, Broker, Audit, Host, Clk> ExtensionLifecycle<Store, Cat, Broker, Audit, Host, Clk>
where
    Store: PackageDataStore,
    Cat: Catalog,
    Broker: PermissionBroker<Store::Tx>,
    Audit: AuditSink<Store::Tx>,
    Host: ReleaseHost,
    Clk: Clock,
{
    /// Uninstall `package_id` from the profile and delete its data. Idempotent: a repeat finds no install and no
    /// rows and deletes nothing.
    ///
    /// # Errors
    ///
    /// `program_cannot_consent` for a program, `not_found` or `forbidden` for the profile, `plan_stale` when the
    /// install row moved, `host_unavailable` for a port failure.
    pub async fn delete_data(
        &self,
        actor: &Actor,
        profile_id: Option<ProfileId>,
        package_id: &PackageId,
    ) -> Result<DataRemoval, LifecycleError> {
        if actor.kind != ActorKind::Person {
            return Err(ErrorCode::ProgramCannotConsent.into());
        }
        let mut tx = self.store.begin().await?;
        let profile = self
            .resolve_profile(&mut tx, actor, profile_id, ProfileAccess::Manage)
            .await?;
        self.store.lock_profile(&mut tx, profile.id).await?;
        // Re-read under the lock: the revision fence below compares against it.
        let profile = self
            .store
            .profile(&mut tx, profile.id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        let operation_id = OperationId::new_v7();

        let mut superseded = None;
        let removed_install = match self
            .store
            .live_install(&mut tx, profile.id, package_id)
            .await?
        {
            Some(install) => {
                let mut after = install.clone();
                after.state = InstallState::Removed;
                after.enabled = false;
                after.restart_scope = None;
                after.generation += 1;
                after.revision += 1;
                after.removed_at = Some(self.clock.now());
                if !self
                    .store
                    .update_install(&mut tx, &after, install.revision)
                    .await?
                {
                    return Err(ErrorCode::PlanStale.into());
                }
                self.broker
                    .revoke_install(&mut tx, install.id, operation_id)
                    .await?;
                if install.enabled {
                    superseded = Some((install.id, install.generation));
                }
                self.audit
                    .record(
                        &mut tx,
                        &entry(
                            actor,
                            Some(operation_id),
                            &profile,
                            Some(&after),
                            AuditAction::Remove,
                            Some(AuditDecision::Allow),
                            RESULT_OK,
                        ),
                    )
                    .await?;
                Some(install.id)
            }
            None => None,
        };

        let rows = self
            .store
            .delete_package_data(&mut tx, profile.id, package_id)
            .await?;
        let mut deleted = entry(
            actor,
            Some(operation_id),
            &profile,
            None,
            AuditAction::DeleteData,
            Some(AuditDecision::Allow),
            RESULT_OK,
        );
        deleted.package_id = Some(package_id.clone());
        self.audit.record(&mut tx, &deleted).await?;

        if removed_install.is_some()
            && !self
                .store
                .bump_profile_revision(&mut tx, profile.id, profile.revision)
                .await?
        {
            return Err(ErrorCode::PlanStale.into());
        }
        self.store.commit(tx).await?;

        if let Some((install_id, generation)) = superseded {
            self.host.deactivate(install_id, generation).await;
        }
        Ok(DataRemoval {
            operation_id,
            removed_install,
            rows,
        })
    }

    /// Delete expired plans that were never applied and settled operations past retention, with their consents.
    /// A `confirmed` operation is left for `recover`. Returns the number of operation rows deleted.
    ///
    /// # Errors
    ///
    /// `host_unavailable` for a port failure.
    pub async fn purge_plans(&self, now: DateTime<Utc>) -> Result<u64, LifecycleError> {
        Ok(self
            .store
            .purge_operations(
                now - Duration::days(EXPIRED_PLAN_RETENTION_DAYS),
                now - Duration::days(SETTLED_OPERATION_RETENTION_DAYS),
                PURGE_BATCH,
            )
            .await?)
    }
}
