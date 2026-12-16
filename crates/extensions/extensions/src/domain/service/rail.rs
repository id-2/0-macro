//! The rail limit at plan and apply: the enabled packages of a profile hold
//! at most [`extension_manifest::RAIL_PANEL_LIMIT`] extension rail panels. Plan lists a
//! refused enable in `blockedBy`; apply refuses it under the profile lock.

use std::collections::BTreeMap;

use super::ExtensionLifecycle;
use crate::domain::lifecycle;
use crate::domain::models::{
    Change, ChangeKind, ErrorCode, Install, PackageId, PortError, ProfileId,
};
use crate::domain::ports::{
    AuditSink, Catalog, Clock, LifecycleStore, PermissionBroker, ReleaseHost,
};

/// Rail panels held per enabled package, updated as a plan's enables fit.
pub(super) struct RailBudget {
    held: BTreeMap<PackageId, u32>,
}

impl RailBudget {
    /// Admit one change. Only an enable of a package that is off can add
    /// panels; an update, a rollback or a part change of an enabled package
    /// keeps its place even when the profile is over the limit.
    pub(super) fn admit(
        &mut self,
        change: &Change,
        install: Option<&Install>,
        adding: u32,
    ) -> Result<(), ErrorCode> {
        if change.kind != ChangeKind::Enable
            || install.is_none_or(|install| install.enabled)
            || self.held.contains_key(&change.package_id)
        {
            return Ok(());
        }
        lifecycle::check_rail_room(self.held.values().sum(), adding)?;
        if adding > 0 {
            self.held.insert(change.package_id.clone(), adding);
        }
        Ok(())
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
    /// Rail panels the enabled installs of the profile hold now.
    pub(super) async fn rail_budget(
        &self,
        tx: &mut Store::Tx,
        profile_id: ProfileId,
    ) -> Result<RailBudget, PortError> {
        let mut held = BTreeMap::new();
        for install in self.store.live_installs(tx, profile_id).await? {
            if !install.enabled {
                continue;
            }
            let count = self
                .catalog
                .rail_panels(&install.package_id, &install.active_version)
                .await?;
            if count > 0 {
                held.insert(install.package_id, count);
            }
        }
        Ok(RailBudget { held })
    }

    /// Rail panels the release an enable switches on declares.
    pub(super) async fn rail_adding(
        &self,
        change: &Change,
        install: Option<&Install>,
    ) -> Result<u32, PortError> {
        match (change.kind, install) {
            (ChangeKind::Enable, Some(install)) if !install.enabled => {
                self.catalog
                    .rail_panels(&change.package_id, &install.active_version)
                    .await
            }
            _ => Ok(0),
        }
    }
}
