//! In-memory fakes for the authority ports. The Postgres twin in `outbound/authority_pg` must pass the same
//! behaviour: unique live `(machine, resource_key)`, updates by id and expected state, one allow row per hour.

use super::capability::{Capability, CapabilityStatus, ObjectKind, Scope, Target, Validity};
use super::consent::{ConsentPorts, ConsentService};
use super::decide::Broker;
use super::ids::{
    ConsentId, GrantId, InstallId, LeaseId, OperationId, PackageId, PlanDigest, ProfileId, TeamId,
};
use super::lease::{LeaseLimits, LeasePorts, LeaseRow, LeaseService, LeaseState, StopReason};
use super::model::{
    Actor, ActorKind, Audience, AuditEntry, AuthorityError, Grant, GrantRequest, GrantSnapshot,
    InstallView, PlanForConsent, RevokeCommit, TeamPolicy,
};
use super::ports::{
    AdapterAvailability, AuditWrite, AuthorityAudit, AuthorityStore, CallerRights, Clock,
    EffectiveInstalls, ExecutorAnswer, ExecutorChannel, InFlightCalls, LeaseStore,
    ListenerRegistry, Observation, PlanReader, ProfileAccess, ResourceObserver,
};
use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use harness_id::HarnessId;
use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::Mutex;
use uuid::Uuid;

/// `2027-01-01T00:00:00Z`.
pub fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0)
        .single()
        .expect("valid time")
}

/// A clock that moves only when a test moves it.
pub struct FakeClock(Mutex<DateTime<Utc>>);

impl FakeClock {
    /// A clock at [`start`].
    pub fn new() -> Self {
        Self(Mutex::new(start()))
    }

    /// Move forward.
    pub fn advance(&self, by: TimeDelta) {
        let mut now = self.0.lock().expect("clock lock");
        *now += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock lock")
    }
}

/// A stored consent row.
#[derive(Debug, Clone)]
pub struct ConsentRow {
    pub id: ConsentId,
    pub operation: OperationId,
    pub digest: PlanDigest,
    pub profile: ProfileId,
    pub granted_by: RoxUserIdStr<'static>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
}

/// One in-flight host-mediated call.
#[derive(Debug, Clone)]
pub struct Call {
    pub install: InstallId,
    pub epoch: i64,
    pub cancelled: bool,
}

/// One registered listener.
#[derive(Debug, Clone)]
pub struct Listener {
    pub install: InstallId,
    pub requires: Capability,
    pub registered: bool,
}

/// A published resource: machine and resource key.
pub type PublishedKey = (HarnessId, String);

/// A stored revocation: operation id, install, capabilities, result.
pub type RevocationRow = (OperationId, InstallId, Vec<Capability>, RevokeCommit);

/// Everything the fakes hold. Tests set rows directly.
#[derive(Default)]
pub struct State {
    pub installs: Vec<InstallView>,
    pub managers: Vec<(RoxUserIdStr<'static>, ProfileId)>,
    pub team_admins: Vec<(RoxUserIdStr<'static>, TeamId)>,
    pub user_teams: Vec<(RoxUserIdStr<'static>, TeamId)>,
    pub plans: Vec<PlanForConsent>,
    /// Targets on which a user has no right without any extension.
    pub rights_missing: Vec<(RoxUserIdStr<'static>, Target)>,
    pub available: BTreeSet<Capability>,
    pub grants: Vec<Grant>,
    pub policies: Vec<(TeamId, PackageId, TeamPolicy)>,
    pub consents: Vec<ConsentRow>,
    pub revocations: Vec<RevocationRow>,
    pub leases: Vec<(LeaseRow, Option<DateTime<Utc>>)>,
    pub audit: Vec<AuditEntry>,
    pub allow_marks: BTreeSet<(InstallId, Capability, DateTime<Utc>)>,
    pub calls: Vec<Call>,
    pub listeners: Vec<Listener>,
    pub audit_down: bool,
    /// Users in safe mode.
    pub safe_mode: Vec<RoxUserIdStr<'static>>,
}

/// One object that implements every storage and lifecycle port over [`State`].
#[derive(Default)]
pub struct World(pub Mutex<State>);

impl World {
    /// Run `f` on the state.
    pub fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.0.lock().expect("world lock");
        f(&mut state)
    }

    /// Audit rows of one action, in order.
    pub fn audit_actions(&self) -> Vec<&'static str> {
        self.with(|state| {
            state
                .audit
                .iter()
                .map(|entry| entry.action.as_str())
                .collect()
        })
    }

    /// One lease row.
    pub fn lease(&self, id: LeaseId) -> LeaseRow {
        self.with(|state| {
            state
                .leases
                .iter()
                .find(|(row, _)| row.id == id)
                .map(|(row, _)| row.clone())
                .expect("lease row")
        })
    }
}

#[async_trait]
impl EffectiveInstalls for World {
    async fn effective_install(
        &self,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<InstallView>, AuthorityError> {
        // A profile is reachable by its managers. Team installs win over personal ones.
        let found = self.with(|state| {
            if state
                .safe_mode
                .iter()
                .any(|held| held.as_ref() == user.as_ref())
            {
                return None;
            }
            let reachable: Vec<InstallView> = state
                .installs
                .iter()
                .filter(|install| &install.package == package && !install.removed)
                .filter(|install| {
                    state.managers.iter().any(|(manager, profile)| {
                        manager.as_ref() == user.as_ref() && *profile == install.profile
                    }) || install.team.is_some_and(|team| {
                        state.user_teams.iter().any(|(member, joined)| {
                            member.as_ref() == user.as_ref() && *joined == team
                        })
                    })
                })
                .cloned()
                .collect();
            reachable
                .iter()
                .find(|install| install.team.is_some())
                .or_else(|| reachable.first())
                .cloned()
        });
        Ok(found)
    }

    async fn install(&self, id: InstallId) -> Result<Option<InstallView>, AuthorityError> {
        Ok(self.with(|state| {
            state
                .installs
                .iter()
                .find(|install| install.id == id)
                .cloned()
        }))
    }

    async fn in_safe_mode(&self, user: &RoxUserIdStr<'_>) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            state
                .safe_mode
                .iter()
                .any(|held| held.as_ref() == user.as_ref())
        }))
    }
}

#[async_trait]
impl ProfileAccess for World {
    async fn can_manage(
        &self,
        user: &RoxUserIdStr<'_>,
        profile: ProfileId,
    ) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            state
                .managers
                .iter()
                .any(|(manager, owned)| manager.as_ref() == user.as_ref() && *owned == profile)
        }))
    }

    async fn is_team_admin(
        &self,
        user: &RoxUserIdStr<'_>,
        team: TeamId,
    ) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            state
                .team_admins
                .iter()
                .any(|(admin, of)| admin.as_ref() == user.as_ref() && *of == team)
        }))
    }
}

#[async_trait]
impl PlanReader for World {
    async fn plan(&self, operation: OperationId) -> Result<Option<PlanForConsent>, AuthorityError> {
        Ok(self.with(|state| {
            state
                .plans
                .iter()
                .find(|plan| plan.operation == operation)
                .cloned()
        }))
    }
}

#[async_trait]
impl CallerRights for World {
    async fn holds(
        &self,
        user: &RoxUserIdStr<'_>,
        _capability: Capability,
        target: &Target,
    ) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            !state
                .rights_missing
                .iter()
                .any(|(missing, on)| missing.as_ref() == user.as_ref() && on == target)
        }))
    }
}

impl AdapterAvailability for World {
    fn available(&self, capability: Capability) -> bool {
        self.with(|state| state.available.contains(&capability))
    }
}

fn merged_policy(
    state: &State,
    user: &RoxUserIdStr<'_>,
    team: Option<TeamId>,
    package: &PackageId,
) -> Option<TeamPolicy> {
    let teams: Vec<TeamId> = state
        .user_teams
        .iter()
        .filter(|(member, _)| member.as_ref() == user.as_ref())
        .map(|(_, joined)| *joined)
        .chain(team)
        .collect();
    TeamPolicy::merge(
        state
            .policies
            .iter()
            .filter(|(of, for_package, _)| teams.contains(of) && for_package == package)
            .map(|(_, _, policy)| policy.clone()),
    )
}

#[async_trait]
impl AuthorityStore for World {
    async fn snapshot(
        &self,
        install: InstallId,
        epoch: i64,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<GrantSnapshot>, AuthorityError> {
        Ok(self.with(|state| {
            let view = state.installs.iter().find(|row| row.id == install)?;
            if view.authority_epoch != epoch {
                return None;
            }
            let grants = state
                .grants
                .iter()
                .filter(|grant| grant.install == install)
                .filter(|grant| {
                    grant.user.as_ref() == user.as_ref()
                        || grant.audience == super::model::Audience::Team
                })
                .cloned()
                .collect();
            let policy = merged_policy(state, user, view.team, package);
            Some(GrantSnapshot { grants, policy })
        }))
    }

    async fn policy(
        &self,
        user: &RoxUserIdStr<'_>,
        profile_team: Option<TeamId>,
        package: &PackageId,
    ) -> Result<Option<TeamPolicy>, AuthorityError> {
        Ok(self.with(|state| merged_policy(state, user, profile_team, package)))
    }

    async fn consume_once(
        &self,
        grant: GrantId,
        _operation: OperationId,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            match state.grants.iter_mut().find(|row| {
                row.id == grant && row.consumed_at.is_none() && row.revoked_at.is_none()
            }) {
                Some(row) => {
                    row.consumed_at = Some(at);
                    true
                }
                None => false,
            }
        }))
    }

    async fn record_consent(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        profile: ProfileId,
        _package: &PackageId,
        _grants: &[GrantRequest],
        granted_by: &RoxUserIdStr<'_>,
        _at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<ConsentId, AuthorityError> {
        Ok(self.with(|state| {
            if let Some(existing) = state.consents.iter().find(|row| {
                row.operation == operation
                    && row.digest == digest
                    && row.granted_by.as_ref() == granted_by.as_ref()
            }) {
                return existing.id;
            }
            let id = ConsentId::generate();
            state.consents.push(ConsentRow {
                id,
                operation,
                digest,
                profile,
                granted_by: RoxUserIdStr::try_from(granted_by.as_ref().to_owned())
                    .expect("valid user id"),
                expires_at,
                used_at: None,
            });
            id
        }))
    }

    async fn consume_consent_and_grant(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        install: InstallId,
        grants: &[GrantRequest],
        at: DateTime<Utc>,
    ) -> Result<Vec<Grant>, AuthorityError> {
        self.with(|state| {
            let Some(consent) = state.consents.iter_mut().find(|row| {
                row.operation == operation
                    && row.digest == digest
                    && row.used_at.is_none()
                    && row.expires_at > at
            }) else {
                return Err(AuthorityError::ConsentMissing);
            };
            consent.used_at = Some(at);
            let (consent_id, granted_by) = (consent.id, consent.granted_by.clone());

            let written: Vec<Grant> = grants
                .iter()
                .map(|request| Grant {
                    id: GrantId::generate(),
                    install,
                    user: granted_by.clone(),
                    audience: request.audience,
                    capability: request.capability,
                    scope: request.scope.clone(),
                    validity: request.validity,
                    consent: consent_id,
                    consumed_at: None,
                    revoked_at: None,
                })
                .collect();
            state.grants.extend(written.iter().cloned());
            Ok(written)
        })
    }

    async fn revoke(
        &self,
        operation: OperationId,
        install: InstallId,
        capabilities: &[Capability],
        _by: &RoxUserIdStr<'_>,
        at: DateTime<Utc>,
    ) -> Result<RevokeCommit, AuthorityError> {
        self.with(|state| {
            if let Some((_, same_install, same_capabilities, stored)) = state
                .revocations
                .iter()
                .find(|(id, _, _, _)| *id == operation)
            {
                if *same_install != install || same_capabilities != capabilities {
                    return Err(AuthorityError::IdempotencyKeyReused);
                }
                let mut repeat = stored.clone();
                repeat.repeated = true;
                repeat.revoked.clear();
                return Ok(repeat);
            }

            let mut revoked = Vec::new();
            for grant in state.grants.iter_mut().filter(|grant| {
                grant.install == install
                    && capabilities.contains(&grant.capability)
                    && grant.revoked_at.is_none()
            }) {
                grant.revoked_at = Some(at);
                revoked.push(grant.id);
            }

            let view = state
                .installs
                .iter_mut()
                .find(|row| row.id == install)
                .ok_or(AuthorityError::NotFound)?;
            view.authority_epoch += 1;
            let authority_epoch = view.authority_epoch;

            let mut stopping = Vec::new();
            for (row, _) in state.leases.iter_mut().filter(|(row, _)| {
                row.install == install
                    && capabilities.contains(&row.capability)
                    && !row.state.is_terminal()
                    && row.state != LeaseState::Stopping
                    && row.state != LeaseState::CleanupDue
            }) {
                row.stop_reason = Some(StopReason::Revoked);
                // An intent never left the host: it is released, as the Postgres adapter does.
                if row.state == LeaseState::Intent {
                    row.state = LeaseState::Released;
                    continue;
                }
                row.state = LeaseState::Stopping;
                stopping.push(row.id);
            }

            let commit = RevokeCommit {
                revoked,
                authority_epoch,
                stopping,
                committed_at: at,
                repeated: false,
            };
            state
                .revocations
                .push((operation, install, capabilities.to_vec(), commit.clone()));
            Ok(commit)
        })
    }
}

#[async_trait]
impl AuthorityAudit for World {
    async fn record(&self, entry: AuditEntry) -> Result<(), AuditWrite> {
        self.with(|state| {
            if state.audit_down {
                return Err(AuditWrite);
            }
            state.audit.push(entry);
            Ok(())
        })
    }

    async fn record_first_allow(
        &self,
        entry: AuditEntry,
        hour: DateTime<Utc>,
    ) -> Result<bool, AuditWrite> {
        self.with(|state| {
            if state.audit_down {
                return Err(AuditWrite);
            }
            let (Some(install), Some(capability)) = (entry.install, entry.capability) else {
                return Err(AuditWrite);
            };
            if !state.allow_marks.insert((install, capability, hour)) {
                return Ok(false);
            }
            state.audit.push(entry);
            Ok(true)
        })
    }
}

#[async_trait]
impl InFlightCalls for World {
    async fn cancel_below(&self, install: InstallId, epoch: i64) -> usize {
        self.with(|state| {
            let mut count = 0;
            for call in state
                .calls
                .iter_mut()
                .filter(|call| call.install == install && call.epoch < epoch && !call.cancelled)
            {
                call.cancelled = true;
                count += 1;
            }
            count
        })
    }
}

#[async_trait]
impl ListenerRegistry for World {
    async fn stop_requiring(&self, install: InstallId, capabilities: &[Capability]) -> usize {
        self.with(|state| {
            let mut count = 0;
            for listener in state.listeners.iter_mut().filter(|listener| {
                listener.install == install
                    && capabilities.contains(&listener.requires)
                    && listener.registered
            }) {
                listener.registered = false;
                count += 1;
            }
            count
        })
    }
}

fn holds_key(state: LeaseState) -> bool {
    !state.is_terminal()
}

#[async_trait]
impl LeaseStore for World {
    async fn create_intent(
        &self,
        row: LeaseRow,
        limits: LeaseLimits,
    ) -> Result<LeaseRow, AuthorityError> {
        self.with(|state| {
            if let Some((existing, _)) = state
                .leases
                .iter()
                .find(|(existing, _)| existing.operation == row.operation)
            {
                return Ok(existing.clone());
            }
            if let Some((holder, _)) = state.leases.iter().find(|(holder, _)| {
                holder.machine == row.machine
                    && holder.resource_key == row.resource_key
                    && holds_key(holder.state)
            }) {
                return Err(AuthorityError::ResourceBusy {
                    owner_is_you: holder.user == row.user,
                });
            }
            let live = state
                .leases
                .iter()
                .filter(|(other, _)| other.install == row.install && holds_key(other.state))
                .count();
            if i64::try_from(live).unwrap_or(i64::MAX) >= limits.live_per_install {
                return Err(AuthorityError::QuotaExceeded);
            }
            state.leases.push((row.clone(), None));
            Ok(row)
        })
    }

    async fn get(&self, id: LeaseId) -> Result<Option<LeaseRow>, AuthorityError> {
        Ok(self.with(|state| {
            state
                .leases
                .iter()
                .find(|(row, _)| row.id == id)
                .map(|(row, _)| row.clone())
        }))
    }

    async fn advance(
        &self,
        id: LeaseId,
        from: LeaseState,
        to: LeaseState,
        reason: Option<StopReason>,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError> {
        Ok(self.with(|state| {
            let Some((row, terminal_at)) = state
                .leases
                .iter_mut()
                .find(|(row, _)| row.id == id && row.state == from)
            else {
                return false;
            };
            row.state = to;
            if reason.is_some() {
                row.stop_reason = reason;
            }
            if to.is_terminal() {
                *terminal_at = Some(at);
            }
            true
        }))
    }

    async fn due(&self, now: DateTime<Utc>, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError> {
        Ok(self.with(|state| {
            state
                .leases
                .iter()
                .filter(|(row, _)| {
                    row.expires_at <= now
                        && !row.state.is_terminal()
                        && row.state != LeaseState::Stopping
                        && row.state != LeaseState::CleanupDue
                })
                .take(usize::try_from(limit).unwrap_or(0))
                .map(|(row, _)| row.clone())
                .collect()
        }))
    }

    async fn stopping(&self, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError> {
        Ok(self.with(|state| {
            state
                .leases
                .iter()
                .filter(|(row, _)| {
                    matches!(row.state, LeaseState::Stopping | LeaseState::CleanupDue)
                })
                .take(usize::try_from(limit).unwrap_or(0))
                .map(|(row, _)| row.clone())
                .collect()
        }))
    }

    async fn stop_install(
        &self,
        install: InstallId,
        reason: StopReason,
        _at: DateTime<Utc>,
    ) -> Result<Vec<LeaseId>, AuthorityError> {
        Ok(self.with(|state| {
            let mut stopped = Vec::new();
            for (row, _) in state.leases.iter_mut().filter(|(row, _)| {
                row.install == install
                    && !row.state.is_terminal()
                    && row.state != LeaseState::Stopping
                    && row.state != LeaseState::CleanupDue
            }) {
                // An intent never left the host: nothing to clean up.
                if row.state == LeaseState::Intent {
                    row.state = LeaseState::Released;
                    continue;
                }
                row.state = LeaseState::Stopping;
                row.stop_reason = Some(reason);
                stopped.push(row.id);
            }
            stopped
        }))
    }

    async fn purge_terminal(&self, before: DateTime<Utc>) -> Result<u64, AuthorityError> {
        Ok(self.with(|state| {
            let count = state.leases.len();
            state
                .leases
                .retain(|(_, terminal_at)| terminal_at.is_none_or(|at| at >= before));
            u64::try_from(count - state.leases.len()).unwrap_or(0)
        }))
    }
}

/// An executor that publishes resources keyed by `(machine, resource_key)` and answers by lease id only.
#[derive(Default)]
pub struct FakeExecutor {
    /// Live resource per key, with the lease that opened it and the instance key hash it presents.
    pub published: Mutex<HashMap<PublishedKey, (LeaseId, [u8; 32])>>,
    /// Every stop command, in order.
    pub stops: Mutex<Vec<LeaseId>>,
    /// When `true`, every command answers `Unreachable`.
    pub partitioned: Mutex<bool>,
}

impl FakeExecutor {
    /// Simulate a successful apply: the resource is up and presents `instance_key`.
    pub fn publish(&self, machine: HarnessId, key: &str, lease: LeaseId, instance_key: [u8; 32]) {
        let hash: [u8; 32] = Sha256::digest(instance_key).into();
        self.published
            .lock()
            .expect("executor lock")
            .insert((machine, key.to_owned()), (lease, hash));
    }

    /// The lease currently published on a key.
    pub fn holder(&self, machine: HarnessId, key: &str) -> Option<LeaseId> {
        self.published
            .lock()
            .expect("executor lock")
            .get(&(machine, key.to_owned()))
            .map(|(lease, _)| *lease)
    }
}

#[async_trait]
impl ExecutorChannel for FakeExecutor {
    async fn stop(
        &self,
        _machine: HarnessId,
        lease: LeaseId,
        _cleanup: &serde_json::Value,
    ) -> ExecutorAnswer {
        if *self.partitioned.lock().expect("executor lock") {
            return ExecutorAnswer::Unreachable;
        }
        self.stops.lock().expect("executor lock").push(lease);
        let mut published = self.published.lock().expect("executor lock");
        let key = published
            .iter()
            .find(|(_, (holder, _))| *holder == lease)
            .map(|(key, _)| key.clone());
        match key {
            Some(key) => {
                published.remove(&key);
                ExecutorAnswer::Done
            }
            None => ExecutorAnswer::Stale,
        }
    }
}

#[async_trait]
impl ResourceObserver for FakeExecutor {
    async fn observe(
        &self,
        machine: HarnessId,
        lease: LeaseId,
        resource_key: &str,
    ) -> Result<Observation, AuthorityError> {
        let published = self.published.lock().expect("executor lock");
        Ok(match published.get(&(machine, resource_key.to_owned())) {
            Some((holder, hash)) if *holder == lease => Observation {
                present: true,
                instance_hash: Some(*hash),
            },
            Some((_, hash)) => Observation {
                present: true,
                instance_hash: Some(*hash),
            },
            None => Observation {
                present: false,
                instance_hash: None,
            },
        })
    }
}

/// `macro|ann@example.com`.
pub fn ann() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email("ann@example.com").expect("valid email")
}

/// `macro|bob@example.com`.
pub fn bob() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email("bob@example.com").expect("valid email")
}

/// Install `I1`.
pub const I1: InstallId = InstallId(Uuid::from_u128(0x11));
/// Install `I2`.
pub const I2: InstallId = InstallId(Uuid::from_u128(0x12));
/// Personal profile `P1` of ann.
pub const P1: ProfileId = ProfileId(Uuid::from_u128(0x21));
/// Team profile `P2` of team `T1`.
pub const P2: ProfileId = ProfileId(Uuid::from_u128(0x22));
/// Team `T1`.
pub const T1: TeamId = TeamId(Uuid::from_u128(0x31));
/// Machine `M1`.
pub const M1: HarnessId = HarnessId::new_from_uuid(Uuid::from_u128(0x41));
/// Session `S1`.
pub const S1: Uuid = Uuid::from_u128(0x51);
/// Session `S2`.
pub const S2: Uuid = Uuid::from_u128(0x52);

/// Package `acme.share`.
pub fn package() -> PackageId {
    PackageId::parse("acme.share").expect("package id")
}

/// ann in a signed-in session `S1`.
pub fn ann_person() -> Actor {
    Actor {
        user: ann(),
        kind: ActorKind::PersonInSession,
        session: Some(S1),
        operation: None,
    }
}

/// Task `t1`, outside any project or team.
pub fn task_t1() -> Target {
    Target::Entity {
        object: ObjectKind::Task,
        id: "t1".to_owned(),
        project: None,
        team: None,
    }
}

/// A world with install `I1` of `acme.share` 1.0.0 in ann's personal profile `P1`, enabled, epoch 1, and adapters
/// for the 7 enforced capabilities plus `network.publish`.
pub fn base_world() -> Arc<World> {
    let world = Arc::new(World::default());
    world.with(|state| {
        state.installs.push(InstallView {
            id: I1,
            profile: P1,
            package: package(),
            version: "1.0.0".to_owned(),
            owner_user: Some(ann()),
            team: None,
            enabled: true,
            removed: false,
            authority_epoch: 1,
            expires_at: None,
        });
        state.managers.push((ann(), P1));
        state.available = Capability::ALL
            .into_iter()
            .filter(|capability| {
                capability.status() == CapabilityStatus::Enforced
                    || *capability == Capability::NetworkPublish
            })
            .collect();
    });
    world
}

/// A standing grant of `I1` for ann.
pub fn standing_grant(capability: Capability, scope: Scope) -> Grant {
    Grant {
        id: GrantId::generate(),
        install: I1,
        user: ann(),
        audience: Audience::OnlyGranter,
        capability,
        scope,
        validity: Validity::Standing,
        consent: ConsentId(Uuid::from_u128(0x61)),
        consumed_at: None,
        revoked_at: None,
    }
}

/// A broker over `world`.
pub fn broker(world: &Arc<World>, clock: &Arc<FakeClock>) -> Broker {
    Broker::new(
        world.clone(),
        world.clone(),
        world.clone(),
        world.clone(),
        world.clone(),
        clock.clone(),
    )
}

/// A consent service over `world`.
pub fn consent_service(world: &Arc<World>, clock: &Arc<FakeClock>) -> ConsentService {
    ConsentService::new(ConsentPorts {
        plans: world.clone(),
        profiles: world.clone(),
        installs: world.clone(),
        store: world.clone(),
        calls: world.clone(),
        listeners: world.clone(),
        audit: world.clone(),
        clock: clock.clone(),
    })
}

/// A lease service over `world` and `executor`.
pub fn lease_service(
    world: &Arc<World>,
    executor: &Arc<FakeExecutor>,
    clock: &Arc<FakeClock>,
) -> LeaseService {
    LeaseService::new(LeasePorts {
        store: world.clone(),
        installs: world.clone(),
        executor: executor.clone(),
        observer: executor.clone(),
        audit: world.clone(),
        clock: clock.clone(),
    })
}
