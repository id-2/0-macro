//! Temporary enables: an `enable` with a time to live.
//!
//! Apply writes one row with the state the expiry restores and the generation it armed. The row counts only
//! while it is open and the install still has that generation, so a later enable or disable outlives it.
//! [`ExtensionLifecycle::expire_due`] turns due rows back under the profile lock, writes an `expire` audit row
//! that names the arming operation, and closes the row. Readers treat a due row as off before the job runs.

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::{ExtensionLifecycle, Progress, Stop, activation, entry};
use crate::domain::models::{
    Actor, ActorKind, AuditAction, AuditDecision, Change, ChangeKind, ConsentNeed, Install,
    InstallId, LifecycleError, OperationId, PackageId, PartId, ProfileId, RESULT_OK, UserId,
};
use crate::domain::ports::{
    AuditSink, Catalog, Clock, LifecycleStore, PermissionBroker, PortError, ReleaseHost,
};

/// Most due rows one expiry pass turns back.
pub const EXPIRY_BATCH: u32 = 100;

/// One `extension_temporary_enables` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporaryEnable {
    /// Id.
    pub id: Uuid,
    /// Install.
    pub install_id: InstallId,
    /// Profile of the install.
    pub profile_id: ProfileId,
    /// Package of the install.
    pub package_id: PackageId,
    /// When the enable runs out.
    pub expires_at: DateTime<Utc>,
    /// Switch the expiry restores.
    pub revert_enabled: bool,
    /// Parts the expiry restores.
    pub revert_parts: Option<BTreeSet<PartId>>,
    /// Install generation the apply produced; any later change makes the row stale.
    pub armed_generation: u64,
    /// The operation that armed it.
    pub operation_id: OperationId,
    /// The user who armed it; the expiry acts as this user's program.
    pub armed_by: UserId,
    /// Person or program.
    pub actor_kind: ActorKind,
    /// Whether the arming plan needed a person's consent; an extension needs it again.
    pub consent_required: bool,
    /// Creation time.
    pub created_at: DateTime<Utc>,
    /// Set when the row stops counting.
    pub closed_at: Option<DateTime<Utc>>,
}

impl TemporaryEnable {
    /// Whether the row still governs `install`: open and armed at its generation.
    pub fn governs(&self, install: &Install) -> bool {
        self.closed_at.is_none()
            && self.install_id == install.id
            && self.armed_generation == install.generation
    }
}

impl<Store, Cat, Broker, Audit, Host, Clk> ExtensionLifecycle<Store, Cat, Broker, Audit, Host, Clk>
where
    Store: LifecycleStore,
    Cat: Catalog,
    Broker: PermissionBroker<Store::Tx>,
    Audit: AuditSink<Store::Tx>,
    Host: ReleaseHost,
    Clk: Clock,
{
    /// The open row that governs `install`, if any.
    async fn governing(
        &self,
        tx: &mut Store::Tx,
        install: &Install,
    ) -> Result<Option<TemporaryEnable>, PortError> {
        Ok(self
            .store
            .open_temporary(tx, install.id)
            .await?
            .filter(|row| row.governs(install)))
    }

    /// Whether an `enable` needs a person's consent because of a temporary enable: a program that keeps a
    /// temporarily enabled package on for good, or that extends one whose arming plan needed consent.
    pub(super) async fn temporary_consent(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        change: &Change,
        install: Option<&Install>,
    ) -> Result<bool, PortError> {
        let Some(install) = install.filter(|_| change.kind == ChangeKind::Enable) else {
            return Ok(false);
        };
        let Some(open) = self.governing(tx, install).await? else {
            return Ok(false);
        };
        Ok(match change.ttl {
            None => actor.kind == ActorKind::Program,
            Some(_) => open.consent_required,
        })
    }

    /// After the changes of a plan ran: arm a row for every `enable` with a time to live that turned the
    /// package or a part on or extends a governing row, and close the governing row of every `enable` without
    /// one ("keep enabled"). `before` is the install as the plan step read it.
    pub(super) async fn settle_temporary(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation_id: OperationId,
        consent: ConsentNeed,
        progress: &Progress,
    ) -> Result<(), Stop> {
        let now = self.clock.now();
        for (change, before) in &progress.enables {
            let open = self.governing(tx, before).await?;
            let Some(ttl) = change.ttl else {
                if let Some(open) = open {
                    self.store.close_temporary(tx, open.id, now).await?;
                }
                continue;
            };
            let Some(after) = self
                .store
                .live_install(tx, before.profile_id, &before.package_id)
                .await?
            else {
                continue;
            };
            let turned_on = after.generation != before.generation;
            if !after.enabled || (!turned_on && open.is_none()) {
                // Already on for good: a time to live does not make it temporary.
                continue;
            }
            let (revert_enabled, revert_parts) = match &open {
                Some(open) => (open.revert_enabled, open.revert_parts.clone()),
                None => (before.enabled, before.enabled_parts.clone()),
            };
            let row = TemporaryEnable {
                id: Uuid::now_v7(),
                install_id: after.id,
                profile_id: after.profile_id,
                package_id: after.package_id.clone(),
                expires_at: now + Duration::seconds(i64::from(ttl)),
                revert_enabled,
                revert_parts,
                armed_generation: after.generation,
                operation_id,
                armed_by: actor.user_id.clone(),
                actor_kind: actor.kind,
                consent_required: consent == ConsentNeed::Required
                    || open.is_some_and(|open| open.consent_required),
                created_at: now,
                closed_at: None,
            };
            self.store.arm_temporary(tx, &row).await?;
        }
        Ok(())
    }

    /// Turn every due temporary enable back, at most [`EXPIRY_BATCH`]. Each row is its own transaction under
    /// the profile lock; a row another replica holds is skipped. Returns how many installs changed.
    pub async fn expire_due(&self) -> Result<usize, LifecycleError> {
        let now = self.clock.now();
        let mut tx = self.store.begin().await?;
        let due = self.store.due_temporary(&mut tx, now, EXPIRY_BATCH).await?;
        self.store.commit(tx).await?;
        let mut changed = 0;
        for row in due {
            if self.expire_one(&row, now).await? {
                changed += 1;
            }
        }
        Ok(changed)
    }

    async fn expire_one(
        &self,
        row: &TemporaryEnable,
        now: DateTime<Utc>,
    ) -> Result<bool, LifecycleError> {
        let mut tx = self.store.begin().await?;
        self.store.lock_profile(&mut tx, row.profile_id).await?;
        let Some(row) = self.store.claim_temporary(&mut tx, row.id, now).await? else {
            return Ok(false);
        };
        let install = self
            .store
            .live_install(&mut tx, row.profile_id, &row.package_id)
            .await?;
        let profile = self.store.profile(&mut tx, row.profile_id).await?;
        let (Some(install), Some(profile)) = (install.filter(|i| row.governs(i)), profile) else {
            // Removed, changed by hand since, or the profile is gone: nothing to turn back.
            self.store.close_temporary(&mut tx, row.id, now).await?;
            self.store.commit(tx).await?;
            return Ok(false);
        };

        let mut after = install.clone();
        after.enabled = row.revert_enabled;
        after.enabled_parts = row.revert_parts.clone();
        after.generation += 1;
        after.revision += 1;
        if !after.enabled {
            after.restart_scope = None;
        }
        if !self
            .store
            .update_install(&mut tx, &after, install.revision)
            .await?
        {
            return Ok(false);
        }
        if after.enabled && self.host.activate(&activation(&after)).await.is_err() {
            self.host.deactivate(after.id, after.generation).await;
            tracing::warn!(install_id = %after.id.0, "temporary enable expiry: activation failed; retried next pass");
            return Ok(false);
        }
        let actor = Actor {
            user_id: row.armed_by.clone(),
            kind: ActorKind::Program,
            correlation_id: Uuid::now_v7(),
        };
        let audit = entry(
            &actor,
            Some(row.operation_id),
            &profile,
            Some(&after),
            AuditAction::Expire,
            Some(AuditDecision::Allow),
            RESULT_OK,
        );
        self.audit.record(&mut tx, &audit).await?;
        if !self
            .store
            .bump_profile_revision(&mut tx, profile.id, profile.revision)
            .await?
        {
            return Ok(false);
        }
        self.store.close_temporary(&mut tx, row.id, now).await?;
        self.store.commit(tx).await?;
        if install.enabled {
            self.host.deactivate(install.id, install.generation).await;
        }
        Ok(true)
    }
}
