//! In-memory fakes of every lifecycle port.
//!
//! The fake store copies its whole state into a transaction and swaps it back on
//! commit, so a dropped transaction discards every write: the same atomicity the
//! Postgres store gives. Grants, consents and audit rows live in the same state,
//! so the fake broker and the fake audit sink roll back with the profile change,
//! as P4's Postgres adapters must.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, TimeZone, Utc};
use extension_manifest::BotTemplate;
use uuid::Uuid;

use crate::domain::bot_template::BotOrigin;
use crate::domain::bot_template::fakes::FakeBots;
use crate::domain::models::{
    Actor, ActorKind, Admission, AuditEntry, Change, ChangeKind, DataRow, ErrorCode, GrantSnapshot,
    Install, InstallId, InstallSnapshot, Operation, OperationId, OperationPhase, PackageId, PartId,
    PlanDigest, PortError, Profile, ProfileAccess, ProfileId, ProfileOwner, ReleaseFacts,
    RestartScope, Settings, TeamId, UserId, Version,
};
use crate::domain::ports::{
    Activation, AuditSink, Catalog, ChangeReview, ChangeVerdict, Clock, ConsentRedemption,
    ConsentState, LifecycleStore, PermissionBroker, ReleaseHost, TemporaryEnable,
};
use crate::domain::service::ExtensionLifecycle;

/// The review id the fake broker opens for a program.
pub const REVIEW: Uuid = Uuid::from_u128(0x0193_a1b2_0000_7000_8000_0000_0000_0e01);

/// One grant row of the fake broker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeGrant {
    pub capability: String,
    pub revoked: bool,
}

/// Everything the fakes store. Compared whole to prove "nothing changed".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FakeState {
    pub profiles: BTreeMap<ProfileId, Profile>,
    pub selections: BTreeMap<UserId, ProfileId>,
    pub installs: BTreeMap<InstallId, Install>,
    pub settings: BTreeMap<InstallId, Settings>,
    pub snapshots: Vec<InstallSnapshot>,
    pub data: BTreeMap<(ProfileId, PackageId), Vec<DataRow>>,
    pub data_snapshots: BTreeMap<InstallId, Vec<DataRow>>,
    pub operations: BTreeMap<OperationId, Operation>,
    pub grants: BTreeMap<InstallId, Vec<FakeGrant>>,
    /// Consent rows: (plan id, digest) -> used.
    pub consents: BTreeMap<(OperationId, String), bool>,
    pub audit: Vec<AuditEntry>,
    pub temporaries: Vec<TemporaryEnable>,
    pub bot_origins: BTreeMap<Uuid, BotOrigin>,
}

impl FakeState {
    /// Profile rows, installs, settings, snapshots, data and grants: the state a
    /// refusal must not touch. Operations and audit rows are excluded.
    pub fn profile_facts(&self) -> FakeState {
        FakeState {
            operations: BTreeMap::new(),
            audit: Vec::new(),
            consents: BTreeMap::new(),
            ..self.clone()
        }
    }

    /// Active grant names of an install.
    pub fn active_grants(&self, install_id: InstallId) -> BTreeSet<String> {
        self.grants
            .get(&install_id)
            .into_iter()
            .flatten()
            .filter(|grant| !grant.revoked)
            .map(|grant| grant.capability.clone())
            .collect()
    }
}

/// A transaction: a private copy of the state.
pub struct FakeTx {
    pub state: FakeState,
}

#[derive(Debug, thiserror::Error)]
#[error("fake storage failure")]
pub struct FakeError;

/// In-memory [`LifecycleStore`].
#[derive(Clone, Default)]
pub struct FakeStore {
    pub state: Arc<Mutex<FakeState>>,
    /// Commits so far, and the commit number that fails and discards its transaction.
    pub commits: Arc<Mutex<(u32, Option<u32>)>>,
}

impl FakeStore {
    /// Make the `nth` commit from now fail (1 = the next one).
    pub fn fail_commit_in(&self, nth: u32) {
        let mut commits = self.commits.lock().unwrap();
        commits.1 = Some(commits.0 + nth);
    }

    pub fn snapshot(&self) -> FakeState {
        self.state.lock().unwrap().clone()
    }

    pub fn put_data(&self, profile_id: ProfileId, package_id: &PackageId, rows: Vec<DataRow>) {
        self.state
            .lock()
            .unwrap()
            .data
            .insert((profile_id, package_id.clone()), rows);
    }
}

impl LifecycleStore for FakeStore {
    type Tx = FakeTx;

    async fn begin(&self) -> Result<FakeTx, PortError> {
        Ok(FakeTx {
            state: self.state.lock().unwrap().clone(),
        })
    }

    async fn commit(&self, tx: FakeTx) -> Result<(), PortError> {
        let mut commits = self.commits.lock().unwrap();
        commits.0 += 1;
        if commits.1 == Some(commits.0) {
            return Err(PortError::new(FakeError));
        }
        *self.state.lock().unwrap() = tx.state;
        Ok(())
    }

    async fn lock_profile(&self, _: &mut FakeTx, _: ProfileId) -> Result<(), PortError> {
        Ok(())
    }

    async fn profile(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
    ) -> Result<Option<Profile>, PortError> {
        Ok(tx.state.profiles.get(&profile_id).cloned())
    }

    async fn default_profile(
        &self,
        tx: &mut FakeTx,
        owner: &ProfileOwner,
    ) -> Result<Option<Profile>, PortError> {
        Ok(tx
            .state
            .profiles
            .values()
            .find(|profile| profile.is_default && profile.owner == *owner)
            .cloned())
    }

    async fn insert_profile(
        &self,
        tx: &mut FakeTx,
        profile: &Profile,
    ) -> Result<Profile, PortError> {
        if profile.is_default
            && let Some(existing) = self.default_profile(tx, &profile.owner).await?
        {
            return Ok(existing);
        }
        tx.state.profiles.insert(profile.id, profile.clone());
        Ok(profile.clone())
    }

    async fn bump_profile_revision(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
        expected: u64,
    ) -> Result<bool, PortError> {
        match tx.state.profiles.get_mut(&profile_id) {
            Some(profile) if profile.revision == expected => {
                profile.revision += 1;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    async fn selected_profile(
        &self,
        tx: &mut FakeTx,
        user_id: &UserId,
    ) -> Result<Option<ProfileId>, PortError> {
        Ok(tx.state.selections.get(user_id).copied())
    }

    async fn select_profile(
        &self,
        tx: &mut FakeTx,
        user_id: &UserId,
        profile_id: ProfileId,
    ) -> Result<(), PortError> {
        tx.state.selections.insert(user_id.clone(), profile_id);
        Ok(())
    }

    async fn live_install(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> Result<Option<Install>, PortError> {
        Ok(tx
            .state
            .installs
            .values()
            .find(|install| {
                install.profile_id == profile_id
                    && install.package_id == *package_id
                    && install.removed_at.is_none()
            })
            .cloned())
    }

    async fn live_installs(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
    ) -> Result<Vec<Install>, PortError> {
        let mut installs: Vec<Install> = tx
            .state
            .installs
            .values()
            .filter(|install| install.profile_id == profile_id && install.removed_at.is_none())
            .cloned()
            .collect();
        installs.sort_by(|a, b| a.package_id.cmp(&b.package_id));
        Ok(installs)
    }

    async fn insert_install(&self, tx: &mut FakeTx, install: &Install) -> Result<(), PortError> {
        tx.state.installs.insert(install.id, install.clone());
        Ok(())
    }

    async fn update_install(
        &self,
        tx: &mut FakeTx,
        install: &Install,
        expected_revision: u64,
    ) -> Result<bool, PortError> {
        match tx.state.installs.get_mut(&install.id) {
            Some(stored) if stored.revision == expected_revision => {
                // The authority epoch belongs to the broker; the store never writes it.
                let epoch = stored.authority_epoch;
                *stored = install.clone();
                stored.authority_epoch = epoch;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    async fn settings(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<Option<Settings>, PortError> {
        Ok(tx.state.settings.get(&install_id).cloned())
    }

    async fn put_settings(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
        settings: &Settings,
        _: &UserId,
    ) -> Result<(), PortError> {
        tx.state.settings.insert(install_id, settings.clone());
        Ok(())
    }

    async fn insert_snapshot(
        &self,
        tx: &mut FakeTx,
        snapshot: &InstallSnapshot,
    ) -> Result<(), PortError> {
        tx.state.snapshots.push(snapshot.clone());
        Ok(())
    }

    async fn latest_snapshot(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<Option<InstallSnapshot>, PortError> {
        Ok(tx
            .state
            .snapshots
            .iter()
            .filter(|snapshot| snapshot.install_id == install_id)
            .max_by_key(|snapshot| snapshot.id)
            .cloned())
    }

    async fn data_rows(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> Result<Vec<DataRow>, PortError> {
        Ok(tx
            .state
            .data
            .get(&(profile_id, package_id.clone()))
            .cloned()
            .unwrap_or_default())
    }

    async fn replace_data(
        &self,
        tx: &mut FakeTx,
        profile_id: ProfileId,
        package_id: &PackageId,
        rows: &[DataRow],
    ) -> Result<(), PortError> {
        tx.state
            .data
            .insert((profile_id, package_id.clone()), rows.to_vec());
        Ok(())
    }

    async fn replace_data_snapshot(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
        rows: &[DataRow],
    ) -> Result<(), PortError> {
        tx.state.data_snapshots.insert(install_id, rows.to_vec());
        Ok(())
    }

    async fn data_snapshot(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<Vec<DataRow>, PortError> {
        Ok(tx
            .state
            .data_snapshots
            .get(&install_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn delete_data_snapshot(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<(), PortError> {
        tx.state.data_snapshots.remove(&install_id);
        Ok(())
    }

    async fn insert_operation(
        &self,
        tx: &mut FakeTx,
        operation: &Operation,
    ) -> Result<(), PortError> {
        tx.state.operations.insert(operation.id, operation.clone());
        Ok(())
    }

    async fn operation(
        &self,
        tx: &mut FakeTx,
        operation_id: OperationId,
    ) -> Result<Option<Operation>, PortError> {
        Ok(tx.state.operations.get(&operation_id).cloned())
    }

    async fn update_operation(
        &self,
        tx: &mut FakeTx,
        operation: &Operation,
    ) -> Result<(), PortError> {
        tx.state.operations.insert(operation.id, operation.clone());
        Ok(())
    }

    async fn stale_confirmed(
        &self,
        tx: &mut FakeTx,
        claimed_before: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<Operation>, PortError> {
        Ok(tx
            .state
            .operations
            .values()
            .filter(|operation| {
                operation.phase == OperationPhase::Confirmed
                    && operation
                        .claimed_at
                        .is_some_and(|claimed| claimed < claimed_before)
            })
            .take(limit as usize)
            .cloned()
            .collect())
    }

    async fn open_temporary(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<Option<TemporaryEnable>, PortError> {
        Ok(tx
            .state
            .temporaries
            .iter()
            .find(|row| row.install_id == install_id && row.closed_at.is_none())
            .cloned())
    }

    async fn arm_temporary(&self, tx: &mut FakeTx, row: &TemporaryEnable) -> Result<(), PortError> {
        for open in &mut tx.state.temporaries {
            if open.install_id == row.install_id && open.closed_at.is_none() {
                open.closed_at = Some(row.created_at);
            }
        }
        tx.state.temporaries.push(row.clone());
        Ok(())
    }

    async fn close_temporary(
        &self,
        tx: &mut FakeTx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        for row in &mut tx.state.temporaries {
            if row.id == id && row.closed_at.is_none() {
                row.closed_at = Some(at);
            }
        }
        Ok(())
    }

    async fn due_temporary(
        &self,
        tx: &mut FakeTx,
        now: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<TemporaryEnable>, PortError> {
        let mut due: Vec<TemporaryEnable> = tx
            .state
            .temporaries
            .iter()
            .filter(|row| row.closed_at.is_none() && row.expires_at <= now)
            .cloned()
            .collect();
        due.sort_by_key(|row| row.expires_at);
        due.truncate(limit as usize);
        Ok(due)
    }

    async fn claim_temporary(
        &self,
        tx: &mut FakeTx,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<TemporaryEnable>, PortError> {
        Ok(tx
            .state
            .temporaries
            .iter()
            .find(|row| row.id == id && row.closed_at.is_none() && row.expires_at <= now)
            .cloned())
    }

    async fn insert_bot_origin(
        &self,
        tx: &mut FakeTx,
        origin: &BotOrigin,
    ) -> Result<(), PortError> {
        tx.state.bot_origins.insert(origin.bot_id, origin.clone());
        Ok(())
    }

    async fn bot_origins(
        &self,
        tx: &mut FakeTx,
        user_id: &UserId,
    ) -> Result<Vec<BotOrigin>, PortError> {
        Ok(tx
            .state
            .bot_origins
            .values()
            .filter(|origin| origin.user_id == *user_id)
            .cloned()
            .collect())
    }

    async fn lock_bot_installs(&self, _: &mut FakeTx, _: &UserId) -> Result<(), PortError> {
        Ok(())
    }

    async fn bot_origin(
        &self,
        tx: &mut FakeTx,
        user_id: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotOrigin>, PortError> {
        Ok(tx
            .state
            .bot_origins
            .get(&bot_id)
            .filter(|origin| origin.user_id == *user_id)
            .cloned())
    }

    async fn update_bot_origin(
        &self,
        tx: &mut FakeTx,
        origin: &BotOrigin,
    ) -> Result<(), PortError> {
        tx.state.bot_origins.insert(origin.bot_id, origin.clone());
        Ok(())
    }

    async fn delete_bot_origin(&self, tx: &mut FakeTx, bot_id: Uuid) -> Result<(), PortError> {
        tx.state.bot_origins.remove(&bot_id);
        Ok(())
    }
}

/// Catalog contents.
#[derive(Debug, Clone, Default)]
pub struct CatalogState {
    pub sequence: u64,
    pub releases: BTreeMap<(PackageId, Version), ReleaseFacts>,
    pub current: BTreeMap<PackageId, Version>,
    /// Rail panels per release; a release not listed declares none.
    pub rail_panels: BTreeMap<PackageId, u32>,
    /// Bot templates by release; every other release is a package.
    pub bot_templates: BTreeMap<(PackageId, Version), BotTemplate>,
}

/// In-memory [`Catalog`].
#[derive(Clone, Default)]
pub struct FakeCatalog {
    pub state: Arc<Mutex<CatalogState>>,
}

impl FakeCatalog {
    /// Add a release and make it current.
    pub fn publish(&self, release: ReleaseFacts) {
        let mut state = self.state.lock().unwrap();
        state
            .current
            .insert(release.package_id.clone(), release.version.clone());
        state.releases.insert(
            (release.package_id.clone(), release.version.clone()),
            release,
        );
    }

    /// Change the admission of a release without moving the index sequence.
    pub fn set_admission(&self, package_id: &PackageId, version: &Version, admission: Admission) {
        let mut state = self.state.lock().unwrap();
        if let Some(release) = state
            .releases
            .get_mut(&(package_id.clone(), version.clone()))
        {
            release.admission = admission;
        }
    }

    pub fn bump_sequence(&self) {
        self.state.lock().unwrap().sequence += 1;
    }

    /// Every release of the package declares `count` rail panels.
    pub fn set_rail_panels(&self, package_id: &PackageId, count: u32) {
        self.state
            .lock()
            .unwrap()
            .rail_panels
            .insert(package_id.clone(), count);
    }

    /// Publish a bot template release and make it current.
    pub fn publish_template(&self, release: ReleaseFacts, template: BotTemplate) {
        self.state.lock().unwrap().bot_templates.insert(
            (release.package_id.clone(), release.version.clone()),
            template,
        );
        self.publish(release);
    }
}

impl Catalog for FakeCatalog {
    async fn sequence(&self) -> Result<u64, PortError> {
        Ok(self.state.lock().unwrap().sequence)
    }

    async fn current(&self, package_id: &PackageId) -> Result<Option<ReleaseFacts>, PortError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .current
            .get(package_id)
            .and_then(|version| state.releases.get(&(package_id.clone(), version.clone())))
            .cloned())
    }

    async fn release(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Result<Option<ReleaseFacts>, PortError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .releases
            .get(&(package_id.clone(), version.clone()))
            .cloned())
    }

    async fn rail_panels(&self, package_id: &PackageId, _: &Version) -> Result<u32, PortError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .rail_panels
            .get(package_id)
            .copied()
            .unwrap_or(0))
    }

    async fn bot_template(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> Result<Option<BotTemplate>, PortError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .bot_templates
            .get(&(package_id.clone(), version.clone()))
            .cloned())
    }
}

/// Broker configuration.
#[derive(Debug, Clone, Default)]
pub struct BrokerConfig {
    /// Team role answers: (team, user) -> access.
    pub team_access: BTreeMap<(TeamId, UserId), ProfileAccess>,
    /// Packages team policy denies.
    pub denied: BTreeSet<PackageId>,
    /// Capabilities a package's release requests; install, update, rollback and enable ask for the missing ones.
    pub required: BTreeMap<PackageId, Vec<String>>,
}

/// In-memory [`PermissionBroker`] over [`FakeTx`].
#[derive(Clone, Default)]
pub struct FakeBroker {
    pub config: Arc<Mutex<BrokerConfig>>,
}

impl FakeBroker {
    fn missing_grants(&self, tx: &FakeTx, change: &Change, install: Option<&Install>) -> bool {
        let config = self.config.lock().unwrap();
        let Some(required) = config.required.get(&change.package_id) else {
            return false;
        };
        let active = install
            .map(|install| tx.state.active_grants(install.id))
            .unwrap_or_default();
        required
            .iter()
            .any(|capability| !active.contains(capability))
    }
}

impl PermissionBroker<FakeTx> for FakeBroker {
    async fn profile_access(
        &self,
        _: &mut FakeTx,
        actor: &Actor,
        owner: &ProfileOwner,
    ) -> Result<ProfileAccess, PortError> {
        Ok(match owner {
            ProfileOwner::Personal { user_id } if *user_id == actor.user_id => {
                ProfileAccess::Manage
            }
            ProfileOwner::Personal { .. } => ProfileAccess::None,
            ProfileOwner::Team { team_id } => self
                .config
                .lock()
                .unwrap()
                .team_access
                .get(&(*team_id, actor.user_id.clone()))
                .copied()
                .unwrap_or(ProfileAccess::None),
        })
    }

    async fn review_change(
        &self,
        tx: &mut FakeTx,
        review: ChangeReview<'_>,
    ) -> Result<ChangeVerdict, PortError> {
        let denied = matches!(
            review.change.kind,
            ChangeKind::Install | ChangeKind::Enable | ChangeKind::Update | ChangeKind::Rollback
        ) && self
            .config
            .lock()
            .unwrap()
            .denied
            .contains(&review.change.package_id);
        // As the Postgres broker: a change that loads the package asks for the grants it lacks.
        let consent_required = match review.change.kind {
            ChangeKind::Grant => true,
            ChangeKind::Install
            | ChangeKind::Update
            | ChangeKind::Rollback
            | ChangeKind::Enable => self.missing_grants(tx, review.change, review.install),
            ChangeKind::Disable | ChangeKind::Remove | ChangeKind::Configure => false,
        };
        Ok(ChangeVerdict {
            denied: denied.then_some(ErrorCode::PolicyDenied),
            consent_required,
            permission_diff: serde_json::json!({ "package": review.change.package_id.as_str() }),
        })
    }

    async fn redeem_consent(
        &self,
        tx: &mut FakeTx,
        redemption: ConsentRedemption<'_>,
    ) -> Result<ConsentState, PortError> {
        let key = (
            redemption.operation_id,
            redemption.digest.as_str().to_owned(),
        );
        match tx.state.consents.get(&key) {
            Some(false) => {}
            _ => {
                return Ok(ConsentState::Missing {
                    review_id: (redemption.actor.kind == ActorKind::Program).then_some(REVIEW),
                });
            }
        }
        tx.state.consents.insert(key, true);
        let required = self.config.lock().unwrap().required.clone();
        for (change, install_id, _) in redemption.targets {
            let capabilities = match change.kind {
                ChangeKind::Grant => change.capabilities.clone().unwrap_or_default(),
                ChangeKind::Install
                | ChangeKind::Update
                | ChangeKind::Rollback
                | ChangeKind::Enable => required
                    .get(&change.package_id)
                    .cloned()
                    .unwrap_or_default(),
                ChangeKind::Disable | ChangeKind::Remove | ChangeKind::Configure => Vec::new(),
            };
            let grants = tx.state.grants.entry(*install_id).or_default();
            for capability in capabilities {
                if !grants
                    .iter()
                    .any(|grant| grant.capability == capability && !grant.revoked)
                {
                    grants.push(FakeGrant {
                        capability,
                        revoked: false,
                    });
                }
            }
        }
        Ok(ConsentState::Redeemed)
    }

    async fn grant_snapshot(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
    ) -> Result<GrantSnapshot, PortError> {
        let names: Vec<String> = tx.state.active_grants(install_id).into_iter().collect();
        Ok(GrantSnapshot(serde_json::json!(names)))
    }

    async fn restore_grants(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
        snapshot: &GrantSnapshot,
        _: OperationId,
    ) -> Result<(), PortError> {
        let wanted: BTreeSet<String> =
            serde_json::from_value(snapshot.0.clone()).unwrap_or_default();
        let grants = tx.state.grants.entry(install_id).or_default();
        let mut revoked_any = false;
        for grant in grants.iter_mut() {
            if !grant.revoked && !wanted.contains(&grant.capability) {
                grant.revoked = true;
                revoked_any = true;
            }
        }
        for capability in wanted {
            if !grants
                .iter()
                .any(|grant| grant.capability == capability && !grant.revoked)
            {
                grants.push(FakeGrant {
                    capability,
                    revoked: false,
                });
            }
        }
        if revoked_any && let Some(install) = tx.state.installs.get_mut(&install_id) {
            install.authority_epoch += 1;
        }
        Ok(())
    }

    async fn revoke_install(
        &self,
        tx: &mut FakeTx,
        install_id: InstallId,
        _: OperationId,
    ) -> Result<(), PortError> {
        for grant in tx.state.grants.entry(install_id).or_default() {
            grant.revoked = true;
        }
        if let Some(install) = tx.state.installs.get_mut(&install_id) {
            install.authority_epoch += 1;
        }
        Ok(())
    }
}

/// In-memory [`AuditSink`] over [`FakeTx`].
#[derive(Clone, Default)]
pub struct FakeAudit;

impl AuditSink<FakeTx> for FakeAudit {
    async fn record(&self, tx: &mut FakeTx, entry: &AuditEntry) -> Result<(), PortError> {
        tx.state.audit.push(entry.clone());
        Ok(())
    }
}

/// Host state: live generations and injected failures.
#[derive(Debug, Clone, Default)]
pub struct HostState {
    /// Activation result per (package, version).
    pub fail: BTreeMap<(PackageId, Version), ErrorCode>,
    /// Generations whose hook ran and were not deactivated.
    pub live: BTreeSet<(InstallId, u64)>,
    /// Every call, in order.
    pub calls: Vec<String>,
}

/// In-memory [`ReleaseHost`].
#[derive(Clone, Default)]
pub struct FakeHost {
    pub state: Arc<Mutex<HostState>>,
}

impl FakeHost {
    /// Generations of an install that are live in the host.
    pub fn live_for(&self, install_id: InstallId) -> Vec<u64> {
        self.state
            .lock()
            .unwrap()
            .live
            .iter()
            .filter(|(id, _)| *id == install_id)
            .map(|(_, generation)| *generation)
            .collect()
    }

    pub fn calls(&self) -> Vec<String> {
        self.state.lock().unwrap().calls.clone()
    }
}

impl ReleaseHost for FakeHost {
    async fn activate(&self, activation: &Activation) -> Result<(), ErrorCode> {
        let mut state = self.state.lock().unwrap();
        state.calls.push(format!(
            "activate {}@{} g{}",
            activation.package_id, activation.version, activation.generation
        ));
        // The hook ran, so the provisional registrations exist even when it failed.
        state
            .live
            .insert((activation.install_id, activation.generation));
        match state
            .fail
            .get(&(activation.package_id.clone(), activation.version.clone()))
        {
            Some(code) => Err(*code),
            None => Ok(()),
        }
    }

    async fn deactivate(&self, install_id: InstallId, generation: u64) {
        let mut state = self.state.lock().unwrap();
        state.calls.push(format!("deactivate g{generation}"));
        state.live.remove(&(install_id, generation));
    }

    fn validate_settings(
        &self,
        _: &ReleaseFacts,
        value: &serde_json::Value,
    ) -> Result<(), ErrorCode> {
        if value.get("invalid").is_some() {
            Err(ErrorCode::SchemaInvalid)
        } else {
            Ok(())
        }
    }

    fn migrate_settings(
        &self,
        _: &ReleaseFacts,
        to: &ReleaseFacts,
        settings: &Settings,
    ) -> Result<serde_json::Value, ErrorCode> {
        let mut value = settings.value.clone();
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "migrated_to".to_owned(),
                serde_json::json!(to.version.as_str()),
            );
        }
        Ok(value)
    }
}

/// A clock the test moves.
#[derive(Clone)]
pub struct FakeClock(pub Arc<Mutex<DateTime<Utc>>>);

impl Default for FakeClock {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(
            Utc.with_ymd_and_hms(2026, 12, 11, 9, 0, 0).unwrap(),
        )))
    }
}

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// The service over the fakes.
pub type Service =
    ExtensionLifecycle<FakeStore, FakeCatalog, FakeBroker, FakeAudit, FakeHost, FakeClock>;

/// The service and handles to every fake.
pub struct Harness {
    pub service: Service,
    pub store: FakeStore,
    pub catalog: FakeCatalog,
    pub broker: FakeBroker,
    pub host: FakeHost,
    pub clock: FakeClock,
    pub bots: FakeBots,
}

impl Harness {
    pub fn new() -> Self {
        let store = FakeStore::default();
        let catalog = FakeCatalog::default();
        let broker = FakeBroker::default();
        let host = FakeHost::default();
        let clock = FakeClock::default();
        let bots = FakeBots::default();
        let service = ExtensionLifecycle::new(
            store.clone(),
            catalog.clone(),
            broker.clone(),
            FakeAudit,
            host.clone(),
            clock.clone(),
        )
        .with_bot_templates(Arc::new(bots.clone()));
        Self {
            service,
            store,
            catalog,
            broker,
            host,
            clock,
            bots,
        }
    }

    /// Store a consent row for a plan, as P4's `consent` operation would.
    pub fn consent(&self, plan_id: OperationId, digest: &PlanDigest) {
        self.store
            .state
            .lock()
            .unwrap()
            .consents
            .insert((plan_id, digest.as_str().to_owned()), false);
    }

    pub fn host_fails(&self, package_id: &PackageId, version: &Version, code: ErrorCode) {
        self.host
            .state
            .lock()
            .unwrap()
            .fail
            .insert((package_id.clone(), version.clone()), code);
    }
}

/// A person.
pub fn person(id: &str) -> Actor {
    Actor {
        user_id: UserId::new(id),
        kind: ActorKind::Person,
        correlation_id: Uuid::now_v7(),
    }
}

/// A program acting for `id`.
pub fn program(id: &str) -> Actor {
    Actor {
        kind: ActorKind::Program,
        ..person(id)
    }
}

pub fn package(id: &str) -> PackageId {
    PackageId::parse(id).unwrap()
}

pub fn version(raw: &str) -> Version {
    Version::parse(raw).unwrap()
}

pub fn part(raw: &str) -> PartId {
    PartId::parse(raw).unwrap()
}

/// A bundled, allowed release with parts `board` and `digest`.
pub fn release(package_id: &str, raw_version: &str, data_version: u32) -> ReleaseFacts {
    ReleaseFacts {
        package_id: package(package_id),
        version: version(raw_version),
        admission: Admission::Allowed,
        data_version,
        settings_schema_version: data_version,
        default_settings: serde_json::json!({ "columns": 3 }),
        parts: [part("board"), part("digest")].into_iter().collect(),
        restart: None,
        requested_permissions: Vec::new(),
        published_at: None,
        content_hash: String::new(),
        revocation_reason: None,
    }
}

/// A release that needs a client reload.
pub fn release_with_restart(
    package_id: &str,
    raw_version: &str,
    data_version: u32,
) -> ReleaseFacts {
    ReleaseFacts {
        restart: Some(RestartScope::ClientReload),
        ..release(package_id, raw_version, data_version)
    }
}

/// A change with only kind and package.
pub fn change(kind: ChangeKind, package_id: &str) -> Change {
    Change {
        kind,
        package_id: package(package_id),
        version: None,
        parts: None,
        capabilities: None,
        settings: None,
        ttl: None,
        bot: None,
    }
}
