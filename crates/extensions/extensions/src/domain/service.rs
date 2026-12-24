//! The lifecycle service: profiles, plan, apply, cancel, recovery.
//!
//! One service for the web UI, the SDK and the agent tools (contract 6.5). Every
//! mutation runs under the profile lock. `apply` claims the operation in one
//! transaction, then runs every change of the plan, the consent redemption, the
//! grant writes, the audit rows and the activation health checks in a second
//! transaction. Any refusal or failure in the second transaction rolls all of it
//! back, so the profile equals its state before the operation ("restored")
//! without a compensation step that could itself fail.

use std::collections::BTreeSet;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::bot_template::BotTemplateInstaller;
use super::lifecycle::{self, ReleaseTarget};
use super::models::{
    Actor, ActorKind, Application, ApplyOutcome, AuditAction, AuditDecision, AuditEntry, Blocked,
    Change, ChangeKind, ConsentNeed, ErrorCode, Install, InstallId, InstallSnapshot, InstallState,
    InstallView, LifecycleError, MAX_CHANGES_PER_PLAN, MAX_PROFILE_NAME_CHARS, Operation,
    OperationId, OperationPhase, PLAN_TTL_MINUTES, Plan, PlanDigest, PlanEffect, PlannedStep,
    PortError, Profile, ProfileAccess, ProfileId, ProfileOwner, ProfileView, RESULT_OK,
    ReleaseFacts, RestartScope, Settings, TeamId,
};
use super::ports::{
    Activation, AuditSink, Catalog, ChangeReview, Clock, ConsentRedemption, ConsentState,
    LifecycleStore, PermissionBroker, ReleaseHost, SystemClock,
};

#[cfg(test)]
mod fakes;
#[cfg(test)]
mod test;

pub mod bots;
pub mod data;
mod rail;
pub mod temporary;

/// Name stored for a default profile; the client shows a localized name.
pub const DEFAULT_PROFILE_NAME: &str = "default";

/// Most stale operations one recovery pass settles.
pub const RECOVERY_BATCH: u32 = 100;

/// The lifecycle service over its ports.
pub struct ExtensionLifecycle<Store, Cat, Broker, Audit, Host, Clk = SystemClock> {
    store: Store,
    catalog: Cat,
    broker: Broker,
    audit: Audit,
    host: Host,
    clock: Clk,
    /// `None` where no bot service is composed: every template install is refused.
    bots: Option<Arc<dyn BotTemplateInstaller>>,
}

/// Why the apply transaction stopped.
enum Stop {
    /// No consent row for the digest. The operation goes back to `planned`.
    Consent { review_id: Option<Uuid> },
    /// A refusal; nothing changed.
    Refused(ErrorCode),
    /// An activation or health check failed; the transaction rolled back.
    Failed(ErrorCode),
    /// A port failed.
    Port(PortError),
}

impl From<PortError> for Stop {
    fn from(error: PortError) -> Self {
        Stop::Port(error)
    }
}

impl From<ErrorCode> for Stop {
    fn from(code: ErrorCode) -> Self {
        Stop::Refused(code)
    }
}

/// What the apply transaction did, kept outside it so a failure can undo
/// in-process activations.
#[derive(Default)]
struct Progress {
    changed: bool,
    installs: Vec<InstallId>,
    restart: Option<RestartScope>,
    activations: Vec<Activation>,
    /// Activations whose hook ran; undone with `deactivate` if the transaction does not commit.
    activated: Vec<(InstallId, u64)>,
    /// Generations replaced by the transaction; deactivated after commit.
    superseded: Vec<(InstallId, u64)>,
    audit: Vec<AuditEntry>,
    /// `enable` changes with the install before them, for `settle_temporary`.
    enables: Vec<(Change, Install)>,
    /// The bot a template install created. It exists whether or not the transaction commits.
    bot: Option<Uuid>,
    /// The bot the person already had from the template. The run did not create it, so nothing here deletes it.
    existing_bot: Option<Uuid>,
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
    /// Build the service.
    pub fn new(
        store: Store,
        catalog: Cat,
        broker: Broker,
        audit: Audit,
        host: Host,
        clock: Clk,
    ) -> Self {
        Self {
            store,
            catalog,
            broker,
            audit,
            host,
            clock,
            bots: None,
        }
    }

    // ------------------------------------------------------------------ profiles

    /// The caller's default personal profile, created on first read.
    pub async fn ensure_default_profile(&self, actor: &Actor) -> Result<Profile, LifecycleError> {
        let mut tx = self.store.begin().await?;
        let profile = self.default_personal(&mut tx, actor).await?;
        self.store.commit(tx).await?;
        Ok(profile)
    }

    /// Create a profile for the caller or for a team the caller administers.
    pub async fn create_profile(
        &self,
        actor: &Actor,
        owner: ProfileOwner,
        name: &str,
    ) -> Result<Profile, LifecycleError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_PROFILE_NAME_CHARS {
            return Err(ErrorCode::InvalidInput.into());
        }
        let mut tx = self.store.begin().await?;
        if self.access(&mut tx, actor, &owner).await? != ProfileAccess::Manage {
            return Err(ErrorCode::Forbidden.into());
        }
        let profile = Profile {
            id: ProfileId::new_v7(),
            owner,
            name: name.to_owned(),
            is_default: false,
            revision: 0,
            created_by: Some(actor.user_id.clone()),
        };
        let profile = self.store.insert_profile(&mut tx, &profile).await?;
        self.audit
            .record(&mut tx, &profile_created(actor, &profile))
            .await?;
        self.store.commit(tx).await?;
        Ok(profile)
    }

    /// Select one of the caller's personal profiles for every session.
    pub async fn select_profile(
        &self,
        actor: &Actor,
        profile_id: ProfileId,
    ) -> Result<(), LifecycleError> {
        let mut tx = self.store.begin().await?;
        let profile = self
            .store
            .profile(&mut tx, profile_id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        match &profile.owner {
            ProfileOwner::Personal { user_id } if *user_id == actor.user_id => {}
            _ => return Err(ErrorCode::NotFound.into()),
        }
        self.store
            .select_profile(&mut tx, &actor.user_id, profile_id)
            .await?;
        self.store.commit(tx).await?;
        Ok(())
    }

    /// A profile and its live installs. Writes nothing but a missing default profile.
    pub async fn list(
        &self,
        actor: &Actor,
        profile_id: Option<ProfileId>,
    ) -> Result<ProfileView, LifecycleError> {
        let mut tx = self.store.begin().await?;
        let profile = self
            .resolve_profile(&mut tx, actor, profile_id, ProfileAccess::Read)
            .await?;
        let mut installs = Vec::new();
        for install in self.store.live_installs(&mut tx, profile.id).await? {
            let settings = self.store.settings(&mut tx, install.id).await?;
            installs.push(InstallView { install, settings });
        }
        self.store.commit(tx).await?;
        Ok(ProfileView { profile, installs })
    }

    // ------------------------------------------------------------------ plan

    /// Compute and store a plan. Writes one operation row in phase `planned` and
    /// no profile row.
    pub async fn plan(
        &self,
        actor: &Actor,
        profile_id: Option<ProfileId>,
        changes: Vec<Change>,
    ) -> Result<Plan, LifecycleError> {
        if changes.is_empty() || changes.len() > MAX_CHANGES_PER_PLAN {
            return Err(ErrorCode::InvalidInput.into());
        }
        let packages: BTreeSet<_> = changes.iter().map(|change| &change.package_id).collect();
        if packages.len() != changes.len() {
            // One change per package keeps every step's "before" state the stored one.
            return Err(ErrorCode::InvalidInput.into());
        }

        let mut tx = self.store.begin().await?;
        let profile = self
            .resolve_profile(&mut tx, actor, profile_id, ProfileAccess::Manage)
            .await?;
        let catalog_sequence = self.catalog.sequence().await?;
        let mut rail = self.rail_budget(&mut tx, profile.id).await?;

        let mut steps = Vec::with_capacity(changes.len());
        let mut permission_diff = Vec::with_capacity(changes.len());
        let mut blocked_by = Vec::new();
        let mut consent = ConsentNeed::NotRequired;
        for change in &changes {
            let install = self
                .store
                .live_install(&mut tx, profile.id, &change.package_id)
                .await?;
            let (from, to) = self.release_facts(change, install.as_ref()).await?;
            let adding = self.rail_adding(change, install.as_ref()).await?;
            match lifecycle::plan_step(change, install.as_ref(), from.as_ref(), to.as_ref())
                .and_then(|step| rail.admit(change, install.as_ref(), adding).map(|()| step))
            {
                Ok(step) => steps.push(step),
                Err(code) => {
                    blocked_by.push(Blocked {
                        code,
                        package_id: change.package_id.clone(),
                    });
                    steps.push(lifecycle::blocked_step(change));
                }
            }
            let verdict = self
                .broker
                .review_change(
                    &mut tx,
                    ChangeReview {
                        actor,
                        profile: &profile,
                        change,
                        install: install.as_ref(),
                        from: from.as_ref(),
                        to: to.as_ref(),
                    },
                )
                .await?;
            if let Some(code) = verdict.denied {
                blocked_by.push(Blocked {
                    code,
                    package_id: change.package_id.clone(),
                });
            }
            if verdict.consent_required
                || self
                    .temporary_consent(&mut tx, actor, change, install.as_ref())
                    .await?
            {
                consent = ConsentNeed::Required;
            }
            permission_diff.push(verdict.permission_diff);
        }
        let bot = self.preview_bot(&mut tx, actor, &profile, &changes).await?;
        if let Some(preview) = &bot {
            consent = ConsentNeed::Required;
            blocked_by.extend(preview.blocked.clone());
        }

        let now = self.clock.now();
        let plan = Plan::new(
            OperationId::new_v7(),
            profile.id,
            profile.revision,
            catalog_sequence,
            changes,
            PlanEffect {
                profile_kind: profile.owner.kind(),
                steps,
                permission_diff,
                blocked_by,
                bot: bot.map(|planned| planned.preview),
            },
            consent,
            now + Duration::minutes(PLAN_TTL_MINUTES),
        );
        let operation = Operation {
            id: plan.plan_id,
            profile_id: profile.id,
            user_id: actor.user_id.clone(),
            correlation_id: actor.correlation_id,
            phase: OperationPhase::Planned,
            plan: plan.clone(),
            outcome: None,
            claimed_at: None,
            created_at: now,
            settled_at: None,
        };
        self.store.insert_operation(&mut tx, &operation).await?;
        self.store.commit(tx).await?;
        Ok(plan)
    }

    // ------------------------------------------------------------------ apply

    /// Apply a stored plan. Idempotent on `plan_id`: a repeat returns the stored
    /// outcome. A refusal or failure leaves every profile row as it was.
    pub async fn apply(
        &self,
        actor: &Actor,
        plan_id: OperationId,
        digest: &PlanDigest,
    ) -> Result<ApplyOutcome, LifecycleError> {
        // 1. Claim the operation.
        let mut tx = self.store.begin().await?;
        let profile_id = self
            .own_operation(&mut tx, actor, plan_id)
            .await?
            .profile_id;
        self.store.lock_profile(&mut tx, profile_id).await?;
        // Re-read under the lock: another apply may have claimed it meanwhile.
        let mut operation = self.own_operation(&mut tx, actor, plan_id).await?;

        if operation.phase.is_terminal() {
            let outcome = operation
                .outcome
                .clone()
                .unwrap_or_else(|| ApplyOutcome::refused(plan_id, ErrorCode::NotFound));
            self.store.commit(tx).await?;
            return Ok(outcome);
        }
        if operation.phase == OperationPhase::Confirmed {
            return Err(ErrorCode::OperationInProgress.into());
        }
        if *digest != operation.plan.digest {
            return Err(ErrorCode::IdempotencyKeyReused.into());
        }
        // The plan stays as it was, so its owner can still confirm it.
        if operation.plan.effect.bot.is_some() && actor.kind == ActorKind::Program {
            return Err(ErrorCode::ProgramCannotConsent.into());
        }

        let now = self.clock.now();
        let profile = match self.store.profile(&mut tx, operation.profile_id).await? {
            Some(profile) => profile,
            None => {
                return self
                    .settle_refusal(tx, actor, operation, None, ErrorCode::NotFound)
                    .await;
            }
        };
        if let Some(code) = self
            .precheck(&mut tx, actor, &operation, &profile, now)
            .await?
        {
            return self
                .settle_refusal(tx, actor, operation, Some(&profile), code)
                .await;
        }
        operation.phase = OperationPhase::Confirmed;
        operation.claimed_at = Some(now);
        self.store.update_operation(&mut tx, &operation).await?;
        self.store.commit(tx).await?;

        // 2. Run the plan in one transaction.
        let mut tx = self.store.begin().await?;
        self.store.lock_profile(&mut tx, profile.id).await?;
        let mut progress = Progress::default();
        let run = if operation.plan.effect.bot.is_some() {
            self.run_bot_install(&mut tx, actor, &operation, &profile, &mut progress)
                .await
        } else {
            self.run_plan(&mut tx, actor, &operation, &profile, &mut progress)
                .await
        };
        let result = match run {
            Ok(()) => {
                self.commit_run(tx, &mut operation, &profile, &progress)
                    .await
            }
            Err(stop) => {
                drop(tx);
                Err(stop)
            }
        };

        match result {
            Ok(outcome) => {
                for (install_id, generation) in &progress.superseded {
                    self.host.deactivate(*install_id, *generation).await;
                }
                Ok(outcome)
            }
            Err(stop) => {
                for (install_id, generation) in &progress.activated {
                    self.host.deactivate(*install_id, *generation).await;
                }
                if let Some(bot_id) = progress.bot {
                    self.discard_uncommitted_bot(actor, operation.id, bot_id)
                        .await;
                }
                self.settle_stop(actor, operation, &profile, stop).await
            }
        }
    }

    /// Refusals checked before the claim. `None` lets apply run.
    async fn precheck(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation: &Operation,
        profile: &Profile,
        now: DateTime<Utc>,
    ) -> Result<Option<ErrorCode>, LifecycleError> {
        if now > operation.plan.expires_at {
            return Ok(Some(ErrorCode::PlanExpired));
        }
        match self.access(tx, actor, &profile.owner).await? {
            ProfileAccess::Manage => {}
            ProfileAccess::Read => return Ok(Some(ErrorCode::Forbidden)),
            ProfileAccess::None => return Ok(Some(ErrorCode::NotFound)),
        }
        if profile.revision != operation.plan.profile_revision
            || self.catalog.sequence().await? != operation.plan.catalog_sequence
        {
            return Ok(Some(ErrorCode::PlanStale));
        }
        Ok(operation
            .plan
            .effect
            .blocked_by
            .first()
            .map(|blocked| blocked.code))
    }

    /// Every change of the plan, the consent redemption and the activations.
    async fn run_plan(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation: &Operation,
        profile: &Profile,
        progress: &mut Progress,
    ) -> Result<(), Stop> {
        let mut targets = Vec::with_capacity(operation.plan.changes.len());
        let mut rail = self.rail_budget(tx, profile.id).await?;
        for change in &operation.plan.changes {
            let install = self
                .store
                .live_install(tx, profile.id, &change.package_id)
                .await?;
            let (from, to) = self.release_facts(change, install.as_ref()).await?;
            let step = lifecycle::plan_step(change, install.as_ref(), from.as_ref(), to.as_ref())?;
            let adding = self.rail_adding(change, install.as_ref()).await?;
            rail.admit(change, install.as_ref(), adding)?;
            let verdict = self
                .broker
                .review_change(
                    tx,
                    ChangeReview {
                        actor,
                        profile,
                        change,
                        install: install.as_ref(),
                        from: from.as_ref(),
                        to: to.as_ref(),
                    },
                )
                .await?;
            if let Some(code) = verdict.denied {
                return Err(Stop::Refused(code));
            }
            if let (ChangeKind::Enable, Some(before)) = (change.kind, &install) {
                progress.enables.push((change.clone(), before.clone()));
            }
            if !step.changes_state {
                if let Some(install) = &install {
                    targets.push((change.clone(), install.id, install.active_version.clone()));
                }
                continue;
            }

            let after = match change.kind {
                ChangeKind::Install => {
                    let to = to.as_ref().ok_or(ErrorCode::UnknownPackage)?;
                    self.install(tx, actor, profile, change, to).await?
                }
                ChangeKind::Enable | ChangeKind::Disable => {
                    let install = install.as_ref().ok_or(ErrorCode::NotInstalled)?;
                    self.switch_parts(tx, install, change, from.as_ref(), progress)
                        .await?
                }
                ChangeKind::Configure => {
                    let install = install.as_ref().ok_or(ErrorCode::NotInstalled)?;
                    let to = to.as_ref().ok_or(ErrorCode::ReleaseUnknown)?;
                    if !self.configure(tx, actor, install, change, to).await? {
                        targets.push((change.clone(), install.id, install.active_version.clone()));
                        continue;
                    }
                    install.clone()
                }
                ChangeKind::Update => {
                    let install = install.as_ref().ok_or(ErrorCode::NotInstalled)?;
                    let from = from.as_ref().ok_or(ErrorCode::ReleaseUnknown)?;
                    let to = to.as_ref().ok_or(ErrorCode::UnknownPackage)?;
                    self.update(tx, actor, operation, install, from, to, progress)
                        .await?
                }
                ChangeKind::Rollback => {
                    let install = install.as_ref().ok_or(ErrorCode::NotInstalled)?;
                    let to = to.as_ref().ok_or(ErrorCode::ReleaseNotBundled)?;
                    self.rollback(tx, actor, operation, install, to, progress)
                        .await?
                }
                ChangeKind::Remove => {
                    let install = install.as_ref().ok_or(ErrorCode::NotInstalled)?;
                    self.remove(tx, operation, install, progress).await?
                }
                ChangeKind::Grant => install.clone().ok_or(ErrorCode::NotInstalled)?,
            };

            progress.changed = true;
            progress.installs.push(after.id);
            if let Some(scope) = after.restart_scope {
                progress.restart.get_or_insert(scope);
            }
            progress.audit.push(entry(
                actor,
                Some(operation.id),
                profile,
                Some(&after),
                change.kind.into(),
                Some(AuditDecision::Allow),
                RESULT_OK,
            ));
            targets.push((change.clone(), after.id, after.active_version.clone()));
        }

        if operation.plan.consent == ConsentNeed::Required {
            let state = self
                .broker
                .redeem_consent(
                    tx,
                    ConsentRedemption {
                        actor,
                        operation_id: operation.id,
                        digest: &operation.plan.digest,
                        profile_id: profile.id,
                        targets: &targets,
                    },
                )
                .await?;
            match state {
                ConsentState::Redeemed => {}
                ConsentState::Missing { review_id } => return Err(Stop::Consent { review_id }),
                ConsentState::Rejected { code } => return Err(Stop::Refused(code)),
            }
        }
        self.settle_temporary(tx, actor, operation.id, operation.plan.consent, progress)
            .await?;

        // Activation and health check last: grants exist, registrations of the
        // new generation are not routed until the commit below.
        for activation in std::mem::take(&mut progress.activations) {
            let result = self.host.activate(&activation).await;
            progress
                .activated
                .push((activation.install_id, activation.generation));
            result.map_err(Stop::Failed)?;
        }
        Ok(())
    }

    /// Commit the run: audit rows, operation row, profile revision.
    async fn commit_run(
        &self,
        mut tx: Store::Tx,
        operation: &mut Operation,
        profile: &Profile,
        progress: &Progress,
    ) -> Result<ApplyOutcome, Stop> {
        for audit_entry in &progress.audit {
            self.audit.record(&mut tx, audit_entry).await?;
        }
        if progress.changed
            && !self
                .store
                .bump_profile_revision(&mut tx, profile.id, profile.revision)
                .await?
        {
            return Err(Stop::Refused(ErrorCode::PlanStale));
        }
        let outcome = ApplyOutcome {
            operation_id: operation.id,
            application: if progress.restart.is_some() {
                Application::RestartPending
            } else {
                Application::Applied
            },
            changed: progress.changed || progress.bot.is_some(),
            code: None,
            restored: None,
            restart_scope: progress.restart,
            review_id: None,
            installs: progress.installs.clone(),
            bot_id: progress.bot.or(progress.existing_bot),
        };
        operation.phase = OperationPhase::Committed;
        operation.outcome = Some(outcome.clone());
        operation.settled_at = Some(self.clock.now());
        self.store.update_operation(&mut tx, operation).await?;
        self.store.commit(tx).await?;
        Ok(outcome)
    }

    /// Record why the run stopped, in a new transaction.
    async fn settle_stop(
        &self,
        actor: &Actor,
        mut operation: Operation,
        profile: &Profile,
        stop: Stop,
    ) -> Result<ApplyOutcome, LifecycleError> {
        match stop {
            Stop::Port(error) => {
                // The claim stays `confirmed`; `recover` settles it.
                Err(error.into())
            }
            Stop::Consent { review_id } => {
                let mut tx = self.store.begin().await?;
                self.store.lock_profile(&mut tx, profile.id).await?;
                operation.phase = OperationPhase::Planned;
                operation.claimed_at = None;
                self.store.update_operation(&mut tx, &operation).await?;
                self.store.commit(tx).await?;
                Ok(match (actor.kind, review_id) {
                    (ActorKind::Program, review_id) => ApplyOutcome {
                        application: Application::ConfirmationRequired,
                        review_id,
                        code: Some(ErrorCode::ConsentMissing),
                        ..ApplyOutcome::refused(operation.id, ErrorCode::ConsentMissing)
                    },
                    (ActorKind::Person, _) => {
                        ApplyOutcome::refused(operation.id, ErrorCode::ConsentMissing)
                    }
                })
            }
            Stop::Refused(code) => {
                let mut tx = self.store.begin().await?;
                self.store.lock_profile(&mut tx, profile.id).await?;
                self.settle_refusal(tx, actor, operation, Some(profile), code)
                    .await
            }
            Stop::Failed(code) => {
                let mut tx = self.store.begin().await?;
                self.store.lock_profile(&mut tx, profile.id).await?;
                let outcome = ApplyOutcome {
                    application: Application::Failed,
                    restored: Some(true),
                    ..ApplyOutcome::refused(operation.id, code)
                };
                operation.phase = OperationPhase::Restored;
                operation.outcome = Some(outcome.clone());
                operation.settled_at = Some(self.clock.now());
                self.store.update_operation(&mut tx, &operation).await?;
                for change in &operation.plan.changes {
                    let mut failed = entry(
                        actor,
                        Some(operation.id),
                        profile,
                        None,
                        AuditAction::Error,
                        None,
                        code.as_str(),
                    );
                    failed.package_id = Some(change.package_id.clone());
                    self.audit.record(&mut tx, &failed).await?;
                }
                self.store.commit(tx).await?;
                Ok(outcome)
            }
        }
    }

    /// Mark an operation refused with `code`, audit it and commit `tx`.
    async fn settle_refusal(
        &self,
        mut tx: Store::Tx,
        actor: &Actor,
        mut operation: Operation,
        profile: Option<&Profile>,
        code: ErrorCode,
    ) -> Result<ApplyOutcome, LifecycleError> {
        let outcome = ApplyOutcome::refused(operation.id, code);
        operation.phase = OperationPhase::Refused;
        operation.outcome = Some(outcome.clone());
        operation.settled_at = Some(self.clock.now());
        self.store.update_operation(&mut tx, &operation).await?;
        if let Some(profile) = profile {
            for change in &operation.plan.changes {
                let action = if code == ErrorCode::PolicyDenied {
                    AuditAction::PolicyDecision
                } else {
                    change.kind.into()
                };
                let mut refused = entry(
                    actor,
                    Some(operation.id),
                    profile,
                    None,
                    action,
                    Some(AuditDecision::Deny),
                    code.as_str(),
                );
                refused.package_id = Some(change.package_id.clone());
                self.audit.record(&mut tx, &refused).await?;
            }
        }
        self.store.commit(tx).await?;
        Ok(outcome)
    }

    // ------------------------------------------------------------------ changes

    async fn install(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        profile: &Profile,
        change: &Change,
        to: &ReleaseFacts,
    ) -> Result<Install, Stop> {
        let install = Install {
            id: InstallId::new_v7(),
            profile_id: profile.id,
            package_id: change.package_id.clone(),
            state: InstallState::Installed,
            enabled: false,
            enabled_parts: None,
            active_version: to.version.clone(),
            previous_version: None,
            restart_scope: None,
            revision: 0,
            generation: 1,
            authority_epoch: 1,
            created_by: Some(actor.user_id.clone()),
            removed_at: None,
        };
        self.store.insert_install(tx, &install).await?;
        let settings = Settings {
            value: to.default_settings.clone(),
            schema_version: to.settings_schema_version,
            revision: 0,
        };
        self.store
            .put_settings(tx, install.id, &settings, &actor.user_id)
            .await?;
        Ok(install)
    }

    /// Enable or disable the package or some parts. Settings, grants and package
    /// data are not touched.
    async fn switch_parts(
        &self,
        tx: &mut Store::Tx,
        install: &Install,
        change: &Change,
        release: Option<&ReleaseFacts>,
        progress: &mut Progress,
    ) -> Result<Install, Stop> {
        let (enabled, parts) = match change.kind {
            ChangeKind::Enable => {
                let release = release.ok_or(ErrorCode::ReleaseUnknown)?;
                lifecycle::parts_after_enable(install, change.parts.as_ref(), release)?
            }
            _ => lifecycle::parts_after_disable(install, change.parts.as_ref(), release)?,
        };
        let mut after = install.clone();
        after.enabled = enabled;
        after.enabled_parts = parts;
        after.generation += 1;
        after.revision += 1;
        after.restart_scope = if enabled {
            release.and_then(|release| release.restart)
        } else {
            None
        };
        self.write_install(tx, &after, install.revision).await?;
        if install.enabled {
            progress.superseded.push((install.id, install.generation));
        }
        if after.enabled {
            progress.activations.push(activation(&after));
        }
        Ok(after)
    }

    /// Replace settings. `false` when they already equal the request.
    async fn configure(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        install: &Install,
        change: &Change,
        release: &ReleaseFacts,
    ) -> Result<bool, Stop> {
        let value = change.settings.clone().ok_or(ErrorCode::InvalidInput)?;
        self.host.validate_settings(release, &value)?;
        let current = self.store.settings(tx, install.id).await?;
        if current
            .as_ref()
            .is_some_and(|current| current.value == value)
        {
            return Ok(false);
        }
        let settings = Settings {
            value,
            schema_version: release.settings_schema_version,
            revision: current.map_or(0, |current| current.revision + 1),
        };
        self.store
            .put_settings(tx, install.id, &settings, &actor.user_id)
            .await?;
        Ok(true)
    }

    /// Snapshot, copy data when `dataVersion` changes, migrate settings, pin the
    /// current release.
    #[expect(
        clippy::too_many_arguments,
        reason = "the transaction, the caller and the two releases are all read"
    )]
    async fn update(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation: &Operation,
        install: &Install,
        from: &ReleaseFacts,
        to: &ReleaseFacts,
        progress: &mut Progress,
    ) -> Result<Install, Stop> {
        let settings = self.store.settings(tx, install.id).await?;
        let grants = self.broker.grant_snapshot(tx, install.id).await?;
        let data_copied = from.data_version != to.data_version;
        if data_copied {
            let rows = self
                .store
                .data_rows(tx, install.profile_id, &install.package_id)
                .await?;
            self.store
                .replace_data_snapshot(tx, install.id, &rows)
                .await?;
        }
        let snapshot = InstallSnapshot {
            id: Uuid::now_v7(),
            install_id: install.id,
            operation_id: operation.id,
            version: install.active_version.clone(),
            enabled: install.enabled,
            enabled_parts: install.enabled_parts.clone(),
            settings: settings.clone(),
            data_version: from.data_version,
            grants,
            data_copied,
            created_at: self.clock.now(),
        };
        self.store.insert_snapshot(tx, &snapshot).await?;

        if let Some(settings) = &settings {
            let value = self.host.migrate_settings(from, to, settings)?;
            let migrated = Settings {
                value,
                schema_version: to.settings_schema_version,
                revision: settings.revision + 1,
            };
            self.store
                .put_settings(tx, install.id, &migrated, &actor.user_id)
                .await?;
        }

        let (enabled, parts) =
            lifecycle::parts_after_switch(install.enabled, install.enabled_parts.as_ref(), to);
        let mut after = install.clone();
        after.previous_version = Some(install.active_version.clone());
        after.active_version = to.version.clone();
        after.enabled = enabled;
        after.enabled_parts = parts;
        after.generation += 1;
        after.revision += 1;
        after.restart_scope = to.restart;
        self.write_install(tx, &after, install.revision).await?;
        if install.enabled {
            progress.superseded.push((install.id, install.generation));
        }
        if after.enabled {
            progress.activations.push(activation(&after));
        }
        Ok(after)
    }

    /// Pin the previous release and restore the snapshot of the last update:
    /// settings, enabled parts, grant set, package data and its `dataVersion`.
    async fn rollback(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation: &Operation,
        install: &Install,
        to: &ReleaseFacts,
        progress: &mut Progress,
    ) -> Result<Install, Stop> {
        let previous = install
            .previous_version
            .clone()
            .ok_or(ErrorCode::NoPreviousVersion)?;
        let snapshot = self
            .store
            .latest_snapshot(tx, install.id)
            .await?
            .filter(|snapshot| snapshot.version == previous)
            .ok_or(ErrorCode::NoPreviousVersion)?;

        if let Some(saved) = &snapshot.settings {
            let current = self.store.settings(tx, install.id).await?;
            let restored = Settings {
                value: saved.value.clone(),
                schema_version: saved.schema_version,
                revision: current.map_or(0, |current| current.revision + 1),
            };
            self.store
                .put_settings(tx, install.id, &restored, &actor.user_id)
                .await?;
        }
        self.broker
            .restore_grants(tx, install.id, &snapshot.grants, operation.id)
            .await?;
        if snapshot.data_copied {
            let rows = self.store.data_snapshot(tx, install.id).await?;
            self.store
                .replace_data(tx, install.profile_id, &install.package_id, &rows)
                .await?;
            self.store.delete_data_snapshot(tx, install.id).await?;
        }

        let (enabled, parts) =
            lifecycle::parts_after_switch(snapshot.enabled, snapshot.enabled_parts.as_ref(), to);
        let mut after = install.clone();
        after.active_version = previous;
        // A rollback is not undone by another rollback: the next one needs a new update.
        after.previous_version = None;
        after.enabled = enabled;
        after.enabled_parts = parts;
        after.generation += 1;
        after.revision += 1;
        after.restart_scope = to.restart;
        self.write_install(tx, &after, install.revision).await?;
        if install.enabled {
            progress.superseded.push((install.id, install.generation));
        }
        if after.enabled {
            progress.activations.push(activation(&after));
        }
        Ok(after)
    }

    /// Tombstone the install and revoke its grants. Package data and settings stay.
    async fn remove(
        &self,
        tx: &mut Store::Tx,
        operation: &Operation,
        install: &Install,
        progress: &mut Progress,
    ) -> Result<Install, Stop> {
        let mut after = install.clone();
        after.state = InstallState::Removed;
        after.enabled = false;
        after.restart_scope = None;
        after.generation += 1;
        after.revision += 1;
        after.removed_at = Some(self.clock.now());
        self.write_install(tx, &after, install.revision).await?;
        self.broker
            .revoke_install(tx, install.id, operation.id)
            .await?;
        if install.enabled {
            progress.superseded.push((install.id, install.generation));
        }
        Ok(after)
    }

    async fn write_install(
        &self,
        tx: &mut Store::Tx,
        install: &Install,
        expected_revision: u64,
    ) -> Result<(), Stop> {
        if self
            .store
            .update_install(tx, install, expected_revision)
            .await?
        {
            Ok(())
        } else {
            Err(Stop::Refused(ErrorCode::PlanStale))
        }
    }

    // ------------------------------------------------------------------ other operations

    /// Cancel a plan that was not claimed. A claimed or settled plan gives `too_late`.
    pub async fn cancel(
        &self,
        actor: &Actor,
        plan_id: OperationId,
    ) -> Result<ApplyOutcome, LifecycleError> {
        let mut tx = self.store.begin().await?;
        let operation = self.own_operation(&mut tx, actor, plan_id).await?;
        self.store
            .lock_profile(&mut tx, operation.profile_id)
            .await?;
        let mut operation = self.own_operation(&mut tx, actor, plan_id).await?;
        match operation.phase {
            OperationPhase::Planned => {}
            OperationPhase::Cancelled => {
                let outcome = operation.outcome.clone();
                self.store.commit(tx).await?;
                return outcome.ok_or_else(|| ErrorCode::TooLate.into());
            }
            _ => return Err(ErrorCode::TooLate.into()),
        }
        let outcome = ApplyOutcome {
            application: Application::Cancelled,
            code: None,
            ..ApplyOutcome::refused(plan_id, ErrorCode::TooLate)
        };
        operation.phase = OperationPhase::Cancelled;
        operation.outcome = Some(outcome.clone());
        operation.settled_at = Some(self.clock.now());
        self.store.update_operation(&mut tx, &operation).await?;
        self.store.commit(tx).await?;
        Ok(outcome)
    }

    /// The stored operation of the caller.
    pub async fn get_operation(
        &self,
        actor: &Actor,
        operation_id: OperationId,
    ) -> Result<Operation, LifecycleError> {
        let mut tx = self.store.begin().await?;
        let operation = self.own_operation(&mut tx, actor, operation_id).await?;
        self.store.commit(tx).await?;
        Ok(operation)
    }

    /// Settle operations whose claim is older than `max_age`. A claimed
    /// operation whose run transaction did not commit changed nothing, so it
    /// ends `restored`. Returns how many were settled.
    pub async fn recover(&self, max_age: Duration) -> Result<usize, LifecycleError> {
        let now = self.clock.now();
        let mut tx = self.store.begin().await?;
        let stale = self
            .store
            .stale_confirmed(&mut tx, now - max_age, RECOVERY_BATCH)
            .await?;
        let mut settled = 0;
        for mut operation in stale {
            self.store
                .lock_profile(&mut tx, operation.profile_id)
                .await?;
            // "Restored" must be true: a bot created before the claim was lost goes first.
            if operation.plan.effect.bot.is_some()
                && !self.discard_bot(&operation.user_id, operation.id.0).await
            {
                continue;
            }
            let outcome = ApplyOutcome {
                application: Application::Failed,
                restored: Some(true),
                ..ApplyOutcome::refused(operation.id, ErrorCode::HostUnavailable)
            };
            operation.phase = OperationPhase::Restored;
            operation.outcome = Some(outcome);
            operation.settled_at = Some(now);
            self.store.update_operation(&mut tx, &operation).await?;
            settled += 1;
        }
        self.store.commit(tx).await?;
        Ok(settled)
    }

    // ------------------------------------------------------------------ helpers

    async fn own_operation(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        operation_id: OperationId,
    ) -> Result<Operation, LifecycleError> {
        match self.store.operation(tx, operation_id).await? {
            Some(operation) if operation.user_id == actor.user_id => Ok(operation),
            _ => Err(ErrorCode::NotFound.into()),
        }
    }

    async fn access(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        owner: &ProfileOwner,
    ) -> Result<ProfileAccess, PortError> {
        match owner {
            ProfileOwner::Personal { user_id } if *user_id == actor.user_id => {
                Ok(ProfileAccess::Manage)
            }
            ProfileOwner::Personal { .. } => Ok(ProfileAccess::None),
            ProfileOwner::Team { .. } => self.broker.profile_access(tx, actor, owner).await,
        }
    }

    async fn default_personal(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
    ) -> Result<Profile, LifecycleError> {
        let owner = ProfileOwner::Personal {
            user_id: actor.user_id.clone(),
        };
        if let Some(profile) = self.store.default_profile(tx, &owner).await? {
            return Ok(profile);
        }
        let candidate = Profile {
            id: ProfileId::new_v7(),
            owner,
            name: DEFAULT_PROFILE_NAME.to_owned(),
            is_default: true,
            revision: 0,
            created_by: Some(actor.user_id.clone()),
        };
        let profile = self.store.insert_profile(tx, &candidate).await?;
        if profile.id == candidate.id {
            self.audit
                .record(tx, &profile_created(actor, &profile))
                .await?;
        }
        Ok(profile)
    }

    /// The target profile: the named one, else the selected one, else the
    /// default personal one. A missing or foreign profile is `not_found`.
    async fn resolve_profile(
        &self,
        tx: &mut Store::Tx,
        actor: &Actor,
        profile_id: Option<ProfileId>,
        need: ProfileAccess,
    ) -> Result<Profile, LifecycleError> {
        let profile_id = match profile_id {
            Some(profile_id) => profile_id,
            None => match self.store.selected_profile(tx, &actor.user_id).await? {
                Some(profile_id) => profile_id,
                None => self.default_personal(tx, actor).await?.id,
            },
        };
        let profile = self
            .store
            .profile(tx, profile_id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        match (self.access(tx, actor, &profile.owner).await?, need) {
            (ProfileAccess::None, _) => Err(ErrorCode::NotFound.into()),
            (ProfileAccess::Read, ProfileAccess::Manage) => Err(ErrorCode::Forbidden.into()),
            _ => Ok(profile),
        }
    }

    /// `(from, to)`: the pinned release and the release the change targets.
    async fn release_facts(
        &self,
        change: &Change,
        install: Option<&Install>,
    ) -> Result<(Option<ReleaseFacts>, Option<ReleaseFacts>), PortError> {
        let from = match install {
            Some(install) => {
                self.catalog
                    .release(&install.package_id, &install.active_version)
                    .await?
            }
            None => None,
        };
        let to = match lifecycle::release_target(change.kind) {
            ReleaseTarget::Current => match (change.kind, change.version.as_ref()) {
                (ChangeKind::Install, Some(requested)) => {
                    match self.catalog.release(&change.package_id, requested).await? {
                        Some(bundled) => Some(bundled),
                        None => self.catalog.current(&change.package_id).await?,
                    }
                }
                _ => self.catalog.current(&change.package_id).await?,
            },
            ReleaseTarget::Active => from.clone(),
            ReleaseTarget::Previous => {
                match install.and_then(|install| install.previous_version.as_ref()) {
                    Some(previous) => self.catalog.release(&change.package_id, previous).await?,
                    None => None,
                }
            }
            ReleaseTarget::None => None,
        };
        Ok((from, to))
    }
}

fn activation(install: &Install) -> Activation {
    Activation {
        install_id: install.id,
        profile_id: install.profile_id,
        package_id: install.package_id.clone(),
        version: install.active_version.clone(),
        generation: install.generation,
        parts: install.enabled_parts.clone(),
    }
}

fn team_of(profile: &Profile) -> Option<TeamId> {
    match &profile.owner {
        ProfileOwner::Team { team_id } => Some(*team_id),
        ProfileOwner::Personal { .. } => None,
    }
}

fn entry(
    actor: &Actor,
    operation_id: Option<OperationId>,
    profile: &Profile,
    install: Option<&Install>,
    action: AuditAction,
    decision: Option<AuditDecision>,
    result_code: &str,
) -> AuditEntry {
    AuditEntry {
        correlation_id: actor.correlation_id,
        operation_id,
        actor_id: actor.user_id.clone(),
        actor_kind: actor.kind,
        team_id: team_of(profile),
        profile_id: Some(profile.id),
        install_id: install.map(|install| install.id),
        package_id: install.map(|install| install.package_id.clone()),
        version: install.and_then(|install| {
            (install.state != InstallState::Removed).then(|| install.active_version.clone())
        }),
        action,
        decision,
        result_code: result_code.to_owned(),
    }
}

fn profile_created(actor: &Actor, profile: &Profile) -> AuditEntry {
    entry(
        actor,
        None,
        profile,
        None,
        AuditAction::ProfileCreate,
        Some(AuditDecision::Allow),
        RESULT_OK,
    )
}

/// Steps that change state, for callers that render a plan.
pub fn changing_steps(plan: &Plan) -> impl Iterator<Item = &PlannedStep> {
    plan.effect.steps.iter().filter(|step| step.changes_state)
}
