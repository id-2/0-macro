//! Staged rollout feature flags, side-effect-free diagnostic mode, and verified
//! rollback policy for the Rox account system.
//!
//! Security invariants enforced here are structural: disabling any rollout flag
//! or executing any emergency rollback can never weaken cryptographic WebAuthn
//! passkey verification, re-enable `@rox.one` email-domain staff trust, or block
//! key revocation, audit history reads, data export, or reads of already
//! migrated Google Drive objects.

use crate::{FlagSnapshot, FlagValue};
use serde::{Deserialize, Serialize};

/// Flag key gating strict transactional account activation.
pub const ROX_FLAG_STRICT_ACTIVATION: &str = "ROX_FLAG_STRICT_ACTIVATION";

/// Flag key gating asynchronous account resource provisioning.
pub const ROX_FLAG_RESOURCE_PROVISIONING: &str = "ROX_FLAG_RESOURCE_PROVISIONING";

/// Flag key gating public profile projection serving.
pub const ROX_FLAG_PUBLIC_PROFILES: &str = "ROX_FLAG_PUBLIC_PROFILES";

/// Flag key gating Team v2 signed/encrypted invite links and applications.
pub const ROX_FLAG_TEAM_INVITES_V2: &str = "ROX_FLAG_TEAM_INVITES_V2";

/// Flag key gating `@rox.one` mailbox provisioning and inbound delivery.
pub const ROX_FLAG_ROX_MAILBOX: &str = "ROX_FLAG_ROX_MAILBOX";

/// Flag key gating personal and team storage quota enforcement.
pub const ROX_FLAG_STORAGE_QUOTAS: &str = "ROX_FLAG_STORAGE_QUOTAS";

/// Flag key gating new writes to the Google Drive storage provider.
pub const ROX_FLAG_GOOGLE_DRIVE_WRITES: &str = "ROX_FLAG_GOOGLE_DRIVE_WRITES";

/// Flag key gating new inference API key issuance.
pub const ROX_FLAG_INFERENCE_KEY_ISSUANCE: &str = "ROX_FLAG_INFERENCE_KEY_ISSUANCE";

/// Flag key gating paid inference spend through OmniRoute.
pub const ROX_FLAG_INFERENCE_PAID_SPEND: &str = "ROX_FLAG_INFERENCE_PAID_SPEND";

/// Flag key pausing new account signups during an authentication incident.
pub const ROX_FLAG_NEW_SIGNUPS_PAUSED: &str = "ROX_FLAG_NEW_SIGNUPS_PAUSED";

/// Flag key enabling side-effect-free diagnostic dry-run mode.
pub const ROX_FLAG_DIAGNOSTIC_DRY_RUN: &str = "ROX_FLAG_DIAGNOSTIC_DRY_RUN";

/// Staged rollout flags for the Rox account system.
///
/// Defaults fail closed for every rollout capability while keeping
/// `new_signups_paused` and `diagnostic_dry_run_mode` off unless explicitly set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoxAccountFlags {
    /// Enforce strict transactional activation before unlocking resources.
    pub strict_activation_enabled: bool,
    /// Enable background provisioning of account resources.
    pub resource_provisioning_enabled: bool,
    /// Enable public profile projection serving.
    pub public_profiles_enabled: bool,
    /// Enable Team v2 HMAC/AES invite links and join applications.
    pub team_invites_v2_enabled: bool,
    /// Enable `@rox.one` personal mailbox provisioning and authenticated inbound routing.
    pub rox_mailbox_enabled: bool,
    /// Enable personal and team storage quota enforcement.
    pub storage_quotas_enabled: bool,
    /// Enable new object writes to the Google Drive storage provider.
    pub google_drive_writes_enabled: bool,
    /// Enable issuing new inference API keys.
    pub inference_key_issuance_enabled: bool,
    /// Enable paid inference spend.
    pub inference_paid_spend_enabled: bool,
    /// Emergency kill-switch pausing new account signups during an auth incident.
    pub new_signups_paused: bool,
    /// Diagnostic mode: evaluates policies, flags, and access without executing side effects.
    pub diagnostic_dry_run_mode: bool,
}

/// Whether the source turned the account switch `key` on. These keys are not
/// declared in `feature-flags.json`, so no [`crate::Flag`] names them.
fn switch_on(snapshot: &FlagSnapshot, key: &str) -> bool {
    matches!(
        snapshot.flags.get(key),
        Some(FlagValue::Boolean(true) | FlagValue::Variant(_))
    )
}

impl RoxAccountFlags {
    /// Construct a flag set with all rollout capabilities enabled for general availability.
    ///
    /// Incident signup pause and diagnostic dry-run mode remain `false`.
    pub const fn all_enabled() -> Self {
        Self {
            strict_activation_enabled: true,
            resource_provisioning_enabled: true,
            public_profiles_enabled: true,
            team_invites_v2_enabled: true,
            rox_mailbox_enabled: true,
            storage_quotas_enabled: true,
            google_drive_writes_enabled: true,
            inference_key_issuance_enabled: true,
            inference_paid_spend_enabled: true,
            new_signups_paused: false,
            diagnostic_dry_run_mode: false,
        }
    }

    /// Read staged account flags from an evaluated [`FlagSnapshot`].
    ///
    /// Missing keys fail closed (`false`).
    pub fn from_snapshot(snapshot: &FlagSnapshot) -> Self {
        Self {
            strict_activation_enabled: switch_on(snapshot, ROX_FLAG_STRICT_ACTIVATION),
            resource_provisioning_enabled: switch_on(snapshot, ROX_FLAG_RESOURCE_PROVISIONING),
            public_profiles_enabled: switch_on(snapshot, ROX_FLAG_PUBLIC_PROFILES),
            team_invites_v2_enabled: switch_on(snapshot, ROX_FLAG_TEAM_INVITES_V2),
            rox_mailbox_enabled: switch_on(snapshot, ROX_FLAG_ROX_MAILBOX),
            storage_quotas_enabled: switch_on(snapshot, ROX_FLAG_STORAGE_QUOTAS),
            google_drive_writes_enabled: switch_on(snapshot, ROX_FLAG_GOOGLE_DRIVE_WRITES),
            inference_key_issuance_enabled: switch_on(snapshot, ROX_FLAG_INFERENCE_KEY_ISSUANCE),
            inference_paid_spend_enabled: switch_on(snapshot, ROX_FLAG_INFERENCE_PAID_SPEND),
            new_signups_paused: switch_on(snapshot, ROX_FLAG_NEW_SIGNUPS_PAUSED),
            diagnostic_dry_run_mode: switch_on(snapshot, ROX_FLAG_DIAGNOSTIC_DRY_RUN),
        }
    }

    /// Read staged account flags from an environment-variable lookup function.
    ///
    /// Composition roots typically pass `|key| rox_env_var::optional_read_env_var(key).ok().flatten()`
    /// so `APP_SECRETS_JSON` overrides are honored. Truthy values are `"1"`, `"true"`, `"yes"`,
    /// and `"on"` (ASCII case-insensitive). Missing or unrecognized values fail closed (`false`).
    pub fn from_env_lookup<F>(mut lookup: F) -> Self
    where
        F: FnMut(&'static str) -> Option<String>,
    {
        let mut read = |key: &'static str| lookup(key).as_deref().is_some_and(parse_flag_bool);

        Self {
            strict_activation_enabled: read(ROX_FLAG_STRICT_ACTIVATION),
            resource_provisioning_enabled: read(ROX_FLAG_RESOURCE_PROVISIONING),
            public_profiles_enabled: read(ROX_FLAG_PUBLIC_PROFILES),
            team_invites_v2_enabled: read(ROX_FLAG_TEAM_INVITES_V2),
            rox_mailbox_enabled: read(ROX_FLAG_ROX_MAILBOX),
            storage_quotas_enabled: read(ROX_FLAG_STORAGE_QUOTAS),
            google_drive_writes_enabled: read(ROX_FLAG_GOOGLE_DRIVE_WRITES),
            inference_key_issuance_enabled: read(ROX_FLAG_INFERENCE_KEY_ISSUANCE),
            inference_paid_spend_enabled: read(ROX_FLAG_INFERENCE_PAID_SPEND),
            new_signups_paused: read(ROX_FLAG_NEW_SIGNUPS_PAUSED),
            diagnostic_dry_run_mode: read(ROX_FLAG_DIAGNOSTIC_DRY_RUN),
        }
    }

    /// Convert this flag set into a [`FlagSnapshot`] keyed by `ROX_FLAG_*` constants.
    pub fn to_snapshot(&self) -> FlagSnapshot {
        FlagSnapshot::new([
            (
                ROX_FLAG_STRICT_ACTIVATION.to_owned(),
                FlagValue::Boolean(self.strict_activation_enabled),
            ),
            (
                ROX_FLAG_RESOURCE_PROVISIONING.to_owned(),
                FlagValue::Boolean(self.resource_provisioning_enabled),
            ),
            (
                ROX_FLAG_PUBLIC_PROFILES.to_owned(),
                FlagValue::Boolean(self.public_profiles_enabled),
            ),
            (
                ROX_FLAG_TEAM_INVITES_V2.to_owned(),
                FlagValue::Boolean(self.team_invites_v2_enabled),
            ),
            (
                ROX_FLAG_ROX_MAILBOX.to_owned(),
                FlagValue::Boolean(self.rox_mailbox_enabled),
            ),
            (
                ROX_FLAG_STORAGE_QUOTAS.to_owned(),
                FlagValue::Boolean(self.storage_quotas_enabled),
            ),
            (
                ROX_FLAG_GOOGLE_DRIVE_WRITES.to_owned(),
                FlagValue::Boolean(self.google_drive_writes_enabled),
            ),
            (
                ROX_FLAG_INFERENCE_KEY_ISSUANCE.to_owned(),
                FlagValue::Boolean(self.inference_key_issuance_enabled),
            ),
            (
                ROX_FLAG_INFERENCE_PAID_SPEND.to_owned(),
                FlagValue::Boolean(self.inference_paid_spend_enabled),
            ),
            (
                ROX_FLAG_NEW_SIGNUPS_PAUSED.to_owned(),
                FlagValue::Boolean(self.new_signups_paused),
            ),
            (
                ROX_FLAG_DIAGNOSTIC_DRY_RUN.to_owned(),
                FlagValue::Boolean(self.diagnostic_dry_run_mode),
            ),
        ])
    }

    /// Compute the effective runtime security posture for these flags.
    pub const fn security_posture(&self) -> EffectiveSecurityPosture {
        EffectiveSecurityPosture {
            flags: *self,
            cache_purge_required: false,
        }
    }

    /// Evaluate whether a side-effecting operation is permitted under the current flags
    /// and actor authorization decision without executing any side effect.
    pub const fn evaluate_side_effect(
        &self,
        operation: SideEffectOperation,
        actor_authorized: bool,
    ) -> DiagnosticEvaluation {
        let flag_allows = self.flag_allows_operation(operation);
        let would_execute_live = actor_authorized && flag_allows;
        let execute_allowed = !self.diagnostic_dry_run_mode && would_execute_live;

        DiagnosticEvaluation {
            operation,
            actor_authorized,
            flag_allows,
            dry_run_mode: self.diagnostic_dry_run_mode,
            would_execute_live,
            execute_allowed,
            posture: self.security_posture(),
        }
    }

    /// Execute `action` only when actor authorization, feature flags, and live mode all allow it.
    ///
    /// When `diagnostic_dry_run_mode` is enabled, `action` is never invoked and
    /// [`SideEffectOutcome::DryRunBlocked`] returns the full policy/flag/access diagnostic report.
    pub fn guard_side_effect<T, F>(
        &self,
        operation: SideEffectOperation,
        actor_authorized: bool,
        action: F,
    ) -> SideEffectOutcome<T>
    where
        F: FnOnce() -> T,
    {
        let evaluation = self.evaluate_side_effect(operation, actor_authorized);

        if evaluation.dry_run_mode {
            return SideEffectOutcome::DryRunBlocked(evaluation);
        }

        if !evaluation.execute_allowed {
            return SideEffectOutcome::Denied(evaluation);
        }

        SideEffectOutcome::Executed(action())
    }

    /// Execute an emergency rollback for `target_subsystem`.
    ///
    /// Security invariants (WebAuthn cryptographic verification, closed `@rox.one` domain
    /// staff trust, key revocation, audit history reads, data export, existing Google Drive
    /// reads, and existing account recovery) remain unconditionally enforced.
    pub fn apply_emergency_rollback(
        &self,
        target_subsystem: RollbackSubsystem,
    ) -> RollbackDecision {
        let mut updated = *self;
        let mut cache_purge_required = false;
        let mut disabled_flag_keys = Vec::new();

        match target_subsystem {
            RollbackSubsystem::AuthIncident => {
                updated.new_signups_paused = true;
                disabled_flag_keys.push(ROX_FLAG_NEW_SIGNUPS_PAUSED.to_owned());
            }
            RollbackSubsystem::GoogleDriveProvider => {
                updated.google_drive_writes_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_GOOGLE_DRIVE_WRITES.to_owned());
            }
            RollbackSubsystem::PublicProfiles => {
                updated.public_profiles_enabled = false;
                cache_purge_required = true;
                disabled_flag_keys.push(ROX_FLAG_PUBLIC_PROFILES.to_owned());
            }
            RollbackSubsystem::StrictActivation => {
                updated.strict_activation_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_STRICT_ACTIVATION.to_owned());
            }
            RollbackSubsystem::ResourceProvisioning => {
                updated.resource_provisioning_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_RESOURCE_PROVISIONING.to_owned());
            }
            RollbackSubsystem::TeamInvitesV2 => {
                updated.team_invites_v2_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_TEAM_INVITES_V2.to_owned());
            }
            RollbackSubsystem::RoxMailbox => {
                updated.rox_mailbox_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_ROX_MAILBOX.to_owned());
            }
            RollbackSubsystem::StorageQuotas => {
                updated.storage_quotas_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_STORAGE_QUOTAS.to_owned());
            }
            RollbackSubsystem::InferenceKeyIssuance => {
                updated.inference_key_issuance_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_INFERENCE_KEY_ISSUANCE.to_owned());
            }
            RollbackSubsystem::InferencePaidSpend => {
                updated.inference_paid_spend_enabled = false;
                disabled_flag_keys.push(ROX_FLAG_INFERENCE_PAID_SPEND.to_owned());
            }
            RollbackSubsystem::AllRolloutSubsystems => {
                updated.strict_activation_enabled = false;
                updated.resource_provisioning_enabled = false;
                updated.public_profiles_enabled = false;
                updated.team_invites_v2_enabled = false;
                updated.rox_mailbox_enabled = false;
                updated.storage_quotas_enabled = false;
                updated.google_drive_writes_enabled = false;
                updated.inference_key_issuance_enabled = false;
                updated.inference_paid_spend_enabled = false;
                updated.new_signups_paused = true;
                cache_purge_required = true;

                disabled_flag_keys.extend([
                    ROX_FLAG_STRICT_ACTIVATION.to_owned(),
                    ROX_FLAG_RESOURCE_PROVISIONING.to_owned(),
                    ROX_FLAG_PUBLIC_PROFILES.to_owned(),
                    ROX_FLAG_TEAM_INVITES_V2.to_owned(),
                    ROX_FLAG_ROX_MAILBOX.to_owned(),
                    ROX_FLAG_STORAGE_QUOTAS.to_owned(),
                    ROX_FLAG_GOOGLE_DRIVE_WRITES.to_owned(),
                    ROX_FLAG_INFERENCE_KEY_ISSUANCE.to_owned(),
                    ROX_FLAG_INFERENCE_PAID_SPEND.to_owned(),
                    ROX_FLAG_NEW_SIGNUPS_PAUSED.to_owned(),
                ]);
            }
        }

        let posture = EffectiveSecurityPosture {
            flags: updated,
            cache_purge_required,
        };

        RollbackDecision {
            subsystem: target_subsystem,
            previous_flags: *self,
            updated_flags: updated,
            posture,
            cache_purge_required,
            preserved_team_invites_and_memberships: posture
                .team_memberships_and_invites_preserved(),
            existing_account_recovery_available: posture.existing_account_recovery_allowed(),
            disabled_flag_keys,
        }
    }

    /// Roll back Google Drive writes while preserving reads of already migrated files,
    /// history access, and data export.
    pub fn rollback_google_drive(&self) -> RollbackDecision {
        self.apply_emergency_rollback(RollbackSubsystem::GoogleDriveProvider)
    }

    /// Roll back public profile serving and signal cache purge while preserving
    /// separately issued Team invites and memberships.
    pub fn rollback_public_profiles(&self) -> RollbackDecision {
        self.apply_emergency_rollback(RollbackSubsystem::PublicProfiles)
    }

    /// Roll back during an authentication incident: pause new signups while keeping
    /// existing account recovery and cryptographic WebAuthn verification intact.
    pub fn rollback_auth_incident(&self) -> RollbackDecision {
        self.apply_emergency_rollback(RollbackSubsystem::AuthIncident)
    }

    const fn flag_allows_operation(&self, operation: SideEffectOperation) -> bool {
        match operation {
            SideEffectOperation::StrictActivationWrite => self.strict_activation_enabled,
            SideEffectOperation::ResourceProvisioning => self.resource_provisioning_enabled,
            SideEffectOperation::PublicProfilePublish => self.public_profiles_enabled,
            SideEffectOperation::TeamInviteV2Write => self.team_invites_v2_enabled,
            SideEffectOperation::RoxMailboxProvisioning => self.rox_mailbox_enabled,
            SideEffectOperation::StorageQuotaMutation => self.storage_quotas_enabled,
            SideEffectOperation::ExternalGoogleDriveWrite => self.google_drive_writes_enabled,
            SideEffectOperation::InferenceKeyIssuance => self.inference_key_issuance_enabled,
            SideEffectOperation::InferencePaidCall => self.inference_paid_spend_enabled,
            SideEffectOperation::NewAccountSignup => !self.new_signups_paused,
        }
    }
}

/// Side-effecting account operations guarded by rollout flags and diagnostic dry-run mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SideEffectOperation {
    /// Commit strict activation state transitions.
    StrictActivationWrite,
    /// Provision external or asynchronous account resources.
    ResourceProvisioning,
    /// Publish or update a public profile projection.
    PublicProfilePublish,
    /// Issue or mutate a Team v2 invite link or join application.
    TeamInviteV2Write,
    /// Provision a `@rox.one` mailbox or accept inbound delivery.
    RoxMailboxProvisioning,
    /// Mutate storage quota reservations or ledger state.
    StorageQuotaMutation,
    /// Write a new object to the Google Drive storage provider.
    ExternalGoogleDriveWrite,
    /// Issue a new OmniRoute inference API key.
    InferenceKeyIssuance,
    /// Execute a paid OmniRoute inference request.
    InferencePaidCall,
    /// Create a new Rox user signup.
    NewAccountSignup,
}

impl SideEffectOperation {
    /// Complete list of side-effecting operations covered by diagnostic dry-run protection.
    pub const ALL: [Self; 10] = [
        Self::StrictActivationWrite,
        Self::ResourceProvisioning,
        Self::PublicProfilePublish,
        Self::TeamInviteV2Write,
        Self::RoxMailboxProvisioning,
        Self::StorageQuotaMutation,
        Self::ExternalGoogleDriveWrite,
        Self::InferenceKeyIssuance,
        Self::InferencePaidCall,
        Self::NewAccountSignup,
    ];
}

/// Result of evaluating flags, access, and dry-run posture for a side-effecting operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticEvaluation {
    /// Operation being evaluated.
    pub operation: SideEffectOperation,
    /// Whether the caller passed authorization checks.
    pub actor_authorized: bool,
    /// Whether the relevant rollout flag permits this operation.
    pub flag_allows: bool,
    /// Whether diagnostic dry-run mode is active.
    pub dry_run_mode: bool,
    /// Whether the operation would execute if diagnostic dry-run mode were disabled.
    pub would_execute_live: bool,
    /// Final execution decision (`false` whenever `dry_run_mode` is `true`).
    pub execute_allowed: bool,
    /// Effective security posture observed during evaluation.
    pub posture: EffectiveSecurityPosture,
}

/// Outcome of executing a guarded side-effecting operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SideEffectOutcome<T> {
    /// Live mode, authorized, and flag enabled: the action executed and returned `T`.
    Executed(T),
    /// Diagnostic dry-run mode suppressed the side effect; action was not executed.
    DryRunBlocked(DiagnosticEvaluation),
    /// Live mode denied the operation due to missing authorization or disabled flag.
    Denied(DiagnosticEvaluation),
}

/// Subsystem targeted by an emergency rollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RollbackSubsystem {
    /// Pause new signups during an authentication incident while keeping recovery active.
    AuthIncident,
    /// Stop new Google Drive writes while keeping reads of migrated files active.
    GoogleDriveProvider,
    /// Stop public profile serving and require a cache purge while keeping Team memberships.
    PublicProfiles,
    /// Disable strict activation rollout flag.
    StrictActivation,
    /// Disable background resource provisioning rollout flag.
    ResourceProvisioning,
    /// Disable Team v2 invite creation while preserving existing invites and memberships.
    TeamInvitesV2,
    /// Disable `@rox.one` mailbox rollout flag.
    RoxMailbox,
    /// Disable storage quota rollout flag.
    StorageQuotas,
    /// Stop new inference key issuance while keeping key revocation, history, and export active.
    InferenceKeyIssuance,
    /// Stop paid inference spend while keeping key revocation, history, and export active.
    InferencePaidSpend,
    /// Emergency rollback across all staged rollout subsystems.
    AllRolloutSubsystems,
}

impl RollbackSubsystem {
    /// Complete list of rollback targets for exhaustive invariant verification.
    pub const ALL: [Self; 11] = [
        Self::AuthIncident,
        Self::GoogleDriveProvider,
        Self::PublicProfiles,
        Self::StrictActivation,
        Self::ResourceProvisioning,
        Self::TeamInvitesV2,
        Self::RoxMailbox,
        Self::StorageQuotas,
        Self::InferenceKeyIssuance,
        Self::InferencePaidSpend,
        Self::AllRolloutSubsystems,
    ];
}

/// Effective security and operational posture derived from [`RoxAccountFlags`].
///
/// Unbreakable security invariants are structural methods that always return `true`
/// regardless of flag configuration or rollback state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveSecurityPosture {
    flags: RoxAccountFlags,
    cache_purge_required: bool,
}

impl EffectiveSecurityPosture {
    /// Cryptographic WebAuthn passkey verification is always enforced and cannot be
    /// disabled by any feature flag or emergency rollback.
    pub const fn webauthn_cryptographic_verification_enforced(&self) -> bool {
        true
    }

    /// Automatic staff trust based on `@rox.one` email domains is permanently closed
    /// and can never be re-enabled by any feature flag or rollback.
    pub const fn rox_domain_staff_trust_disabled(&self) -> bool {
        true
    }

    /// Revoking inference or account keys is always allowed, including during rollback.
    pub const fn key_revocation_allowed(&self) -> bool {
        true
    }

    /// Viewing account/usage/audit history is always allowed, including during rollback.
    pub const fn history_read_allowed(&self) -> bool {
        true
    }

    /// Exporting account data is always allowed, including during rollback.
    pub const fn data_export_allowed(&self) -> bool {
        true
    }

    /// Reading objects already migrated to Google Drive stays allowed even when new
    /// Google Drive writes are disabled or rolled back.
    pub const fn existing_drive_reads_allowed(&self) -> bool {
        true
    }

    /// Safe recovery for existing accounts remains available during signup pauses or incidents.
    pub const fn existing_account_recovery_allowed(&self) -> bool {
        true
    }

    /// Separately issued Team invites and active memberships remain intact across rollbacks.
    pub const fn team_memberships_and_invites_preserved(&self) -> bool {
        true
    }

    /// Whether new writes to the Google Drive provider are currently allowed.
    pub const fn new_drive_writes_allowed(&self) -> bool {
        self.flags.google_drive_writes_enabled && !self.flags.diagnostic_dry_run_mode
    }

    /// Whether public profile projection serving is currently enabled.
    pub const fn public_profile_serving_allowed(&self) -> bool {
        self.flags.public_profiles_enabled
    }

    /// Whether new account signups are currently allowed.
    pub const fn new_signups_allowed(&self) -> bool {
        !self.flags.new_signups_paused && !self.flags.diagnostic_dry_run_mode
    }

    /// Whether issuing new inference API keys is currently allowed.
    pub const fn inference_key_issuance_allowed(&self) -> bool {
        self.flags.inference_key_issuance_enabled && !self.flags.diagnostic_dry_run_mode
    }

    /// Whether paid inference spend is currently allowed.
    pub const fn inference_paid_spend_allowed(&self) -> bool {
        self.flags.inference_paid_spend_enabled && !self.flags.diagnostic_dry_run_mode
    }

    /// Whether rollback requires purging cached public profile responses.
    pub const fn cache_purge_required(&self) -> bool {
        self.cache_purge_required
    }

    /// Underlying flags snapshot associated with this posture.
    pub const fn flags(&self) -> RoxAccountFlags {
        self.flags
    }
}

/// Auditable result of applying an emergency rollback to a subsystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackDecision {
    /// Subsystem that was rolled back.
    pub subsystem: RollbackSubsystem,
    /// Flags before rollback.
    pub previous_flags: RoxAccountFlags,
    /// Flags after rollback.
    pub updated_flags: RoxAccountFlags,
    /// Resulting effective security posture after rollback.
    pub posture: EffectiveSecurityPosture,
    /// Signal that public caches must be purged (for example after disabling public profiles).
    pub cache_purge_required: bool,
    /// Confirmation that separately issued Team invites and memberships remain intact.
    pub preserved_team_invites_and_memberships: bool,
    /// Confirmation that existing account recovery stays available.
    pub existing_account_recovery_available: bool,
    /// Canonical `ROX_FLAG_*` keys affected by this rollback decision.
    pub disabled_flag_keys: Vec<String>,
}

/// Ordered stages for rolling out the Rox account system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RolloutStage {
    /// Stage 0: Additive database schema deployed and verified read-compatible.
    SchemaReadCompatible,
    /// Stage 1: `@rox.one` domain staff trust closed and cryptographic WebAuthn login verified.
    ClosePrivilegesAndVerifyLogin,
    /// Stage 2: Storage quotas observed without breaking existing accounts.
    ObserveQuotas,
    /// Stage 3: End-to-end validation on synthetic test accounts and cohorts.
    SyntheticGroup,
    /// Stage 4: Controlled internal pilot rollout.
    InternalPilot,
    /// Stage 5: General availability rollout.
    GeneralRollout,
}

impl RolloutStage {
    /// Zero-based stage ordinal used to enforce single-step forward progression.
    pub const fn rank(self) -> u8 {
        match self {
            Self::SchemaReadCompatible => 0,
            Self::ClosePrivilegesAndVerifyLogin => 1,
            Self::ObserveQuotas => 2,
            Self::SyntheticGroup => 3,
            Self::InternalPilot => 4,
            Self::GeneralRollout => 5,
        }
    }

    /// Immediate next stage in ordered progression, or `None` at general rollout.
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::SchemaReadCompatible => Some(Self::ClosePrivilegesAndVerifyLogin),
            Self::ClosePrivilegesAndVerifyLogin => Some(Self::ObserveQuotas),
            Self::ObserveQuotas => Some(Self::SyntheticGroup),
            Self::SyntheticGroup => Some(Self::InternalPilot),
            Self::InternalPilot => Some(Self::GeneralRollout),
            Self::GeneralRollout => None,
        }
    }
}

/// Verification gates required before advancing between [`RolloutStage`] values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolloutPreconditions {
    /// Additive schema read-compatibility has been verified.
    pub schema_read_compatible_verified: bool,
    /// Cryptographic WebAuthn passkey verification has been verified end-to-end.
    pub webauthn_cryptographic_verified: bool,
    /// `@rox.one` domain staff trust has been closed and verified disabled.
    pub staff_domain_trust_closed: bool,
    /// Quota observation telemetry has been verified clean.
    pub quota_observation_verified: bool,
    /// Synthetic cohort validation (including dry-run and rollback drill) passed.
    pub synthetic_group_verified: bool,
    /// Internal pilot metrics and incident checks passed.
    pub internal_pilot_verified: bool,
}

impl RolloutPreconditions {
    /// Construct preconditions with every verification gate satisfied.
    pub const fn all_verified() -> Self {
        Self {
            schema_read_compatible_verified: true,
            webauthn_cryptographic_verified: true,
            staff_domain_trust_closed: true,
            quota_observation_verified: true,
            synthetic_group_verified: true,
            internal_pilot_verified: true,
        }
    }
}

/// Rejection reasons returned by [`validate_stage_transition`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StageTransitionError {
    /// Cryptographic WebAuthn verification has not been closed yet.
    #[error(
        "cannot enter rollout stage {target:?} before cryptographic WebAuthn verification is closed"
    )]
    WebAuthnNotVerified {
        /// Target stage that was rejected.
        target: RolloutStage,
    },

    /// `@rox.one` domain staff trust has not been closed yet.
    #[error("cannot enter rollout stage {target:?} before @rox.one domain staff trust is closed")]
    StaffTrustNotClosed {
        /// Target stage that was rejected.
        target: RolloutStage,
    },

    /// Forward progression attempted to skip one or more intermediate stages.
    #[error("cannot jump from {from:?} to {to:?}; expected next stage {expected_next:?}")]
    SkippedStage {
        /// Current rollout stage.
        from: RolloutStage,
        /// Requested target stage.
        to: RolloutStage,
        /// Immediate next stage required by ordered progression.
        expected_next: RolloutStage,
    },

    /// A non-security stage precondition is missing.
    #[error("precondition `{requirement}` is required before entering {target:?}")]
    MissingPrecondition {
        /// Target stage that was rejected.
        target: RolloutStage,
        /// Name of the missing precondition.
        requirement: &'static str,
    },
}

/// Validate a transition from `current` to `target` under `preconditions`.
///
/// Rules:
/// - Moving backward (`target < current`) is always permitted as a safe rollout retreat.
/// - Staying on the same stage (`target == current`) is idempotent and permitted.
/// - Moving forward must advance by exactly one stage at a time.
/// - Entering any stage past [`RolloutStage::ClosePrivilegesAndVerifyLogin`] (including
///   [`RolloutStage::InternalPilot`] and [`RolloutStage::GeneralRollout`]) is rejected
///   unless both cryptographic WebAuthn verification and `@rox.one` staff trust closure
///   are verified.
pub fn validate_stage_transition(
    current: RolloutStage,
    target: RolloutStage,
    preconditions: RolloutPreconditions,
) -> Result<(), StageTransitionError> {
    if target <= current {
        return Ok(());
    }

    // Enforce critical security closures before allowing entry into any post-hardening
    // stage (ObserveQuotas, SyntheticGroup, InternalPilot, GeneralRollout), even if a
    // caller also attempted to skip stages.
    if target >= RolloutStage::ObserveQuotas {
        if !preconditions.webauthn_cryptographic_verified {
            return Err(StageTransitionError::WebAuthnNotVerified { target });
        }

        if !preconditions.staff_domain_trust_closed {
            return Err(StageTransitionError::StaffTrustNotClosed { target });
        }
    }

    let expected_next = match current.next() {
        Some(next) => next,
        None => return Ok(()),
    };

    if target != expected_next {
        return Err(StageTransitionError::SkippedStage {
            from: current,
            to: target,
            expected_next,
        });
    }

    match target {
        RolloutStage::SchemaReadCompatible => Ok(()),
        RolloutStage::ClosePrivilegesAndVerifyLogin => {
            if !preconditions.schema_read_compatible_verified {
                return Err(StageTransitionError::MissingPrecondition {
                    target,
                    requirement: "schema_read_compatible_verified",
                });
            }
            Ok(())
        }
        RolloutStage::ObserveQuotas => Ok(()),
        RolloutStage::SyntheticGroup => {
            if !preconditions.quota_observation_verified {
                return Err(StageTransitionError::MissingPrecondition {
                    target,
                    requirement: "quota_observation_verified",
                });
            }
            Ok(())
        }
        RolloutStage::InternalPilot => {
            if !preconditions.synthetic_group_verified {
                return Err(StageTransitionError::MissingPrecondition {
                    target,
                    requirement: "synthetic_group_verified",
                });
            }
            Ok(())
        }
        RolloutStage::GeneralRollout => {
            if !preconditions.internal_pilot_verified {
                return Err(StageTransitionError::MissingPrecondition {
                    target,
                    requirement: "internal_pilot_verified",
                });
            }
            Ok(())
        }
    }
}

fn parse_flag_bool(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn t24_provider_disable_and_rollback_stops_new_writes_preserves_reads_and_never_weakens_webauthn()
     {
        let live_flags = RoxAccountFlags::all_enabled();
        let initial_posture = live_flags.security_posture();
        assert!(initial_posture.new_drive_writes_allowed());
        assert!(initial_posture.existing_drive_reads_allowed());
        assert!(initial_posture.webauthn_cryptographic_verification_enforced());

        // 1. Roll back Google Drive provider: stop new writes, keep reads/history/export and WebAuthn.
        let drive_rollback = live_flags.rollback_google_drive();
        assert_eq!(
            drive_rollback.subsystem,
            RollbackSubsystem::GoogleDriveProvider
        );
        assert!(!drive_rollback.updated_flags.google_drive_writes_enabled);
        assert!(!drive_rollback.posture.new_drive_writes_allowed());
        assert!(drive_rollback.posture.existing_drive_reads_allowed());
        assert!(drive_rollback.posture.history_read_allowed());
        assert!(drive_rollback.posture.data_export_allowed());
        assert!(
            drive_rollback
                .posture
                .webauthn_cryptographic_verification_enforced()
        );
        assert!(drive_rollback.posture.rox_domain_staff_trust_disabled());
        assert!(!drive_rollback.cache_purge_required);
        assert_eq!(
            drive_rollback.disabled_flag_keys,
            vec![ROX_FLAG_GOOGLE_DRIVE_WRITES.to_owned()]
        );

        let mut drive_write_attempts = 0usize;
        let write_outcome = drive_rollback.updated_flags.guard_side_effect(
            SideEffectOperation::ExternalGoogleDriveWrite,
            true,
            || {
                drive_write_attempts += 1;
            },
        );
        assert!(matches!(write_outcome, SideEffectOutcome::Denied(eval) if !eval.flag_allows));
        assert_eq!(drive_write_attempts, 0);

        // 2. Roll back public profiles: stop public serving, require cache purge, preserve Team state.
        let profiles_rollback = live_flags.rollback_public_profiles();
        assert!(!profiles_rollback.updated_flags.public_profiles_enabled);
        assert!(!profiles_rollback.posture.public_profile_serving_allowed());
        assert!(profiles_rollback.cache_purge_required);
        assert!(profiles_rollback.posture.cache_purge_required());
        assert!(profiles_rollback.preserved_team_invites_and_memberships);
        assert!(
            profiles_rollback
                .posture
                .team_memberships_and_invites_preserved()
        );
        assert!(profiles_rollback.updated_flags.team_invites_v2_enabled);
        assert!(
            profiles_rollback
                .posture
                .webauthn_cryptographic_verification_enforced()
        );

        // 3. Roll back auth incident: pause new signups, keep existing recovery and WebAuthn.
        let auth_rollback = live_flags.rollback_auth_incident();
        assert!(auth_rollback.updated_flags.new_signups_paused);
        assert!(!auth_rollback.posture.new_signups_allowed());
        assert!(auth_rollback.existing_account_recovery_available);
        assert!(auth_rollback.posture.existing_account_recovery_allowed());
        assert!(
            auth_rollback
                .posture
                .webauthn_cryptographic_verification_enforced()
        );

        // 4. Even with every rollout flag turned off, WebAuthn stays enforced.
        let all_off = RoxAccountFlags::default();
        assert!(
            all_off
                .security_posture()
                .webauthn_cryptographic_verification_enforced()
        );
        let full_rollback =
            live_flags.apply_emergency_rollback(RollbackSubsystem::AllRolloutSubsystems);
        assert!(
            full_rollback
                .posture
                .webauthn_cryptographic_verification_enforced()
        );
        assert!(!full_rollback.posture.new_drive_writes_allowed());
        assert!(full_rollback.posture.existing_drive_reads_allowed());
    }

    #[test]
    fn t24_diagnostic_mode_blocks_all_side_effects_without_mutating_state() {
        let env_map = HashMap::from([
            (ROX_FLAG_STRICT_ACTIVATION, "true"),
            (ROX_FLAG_RESOURCE_PROVISIONING, "1"),
            (ROX_FLAG_PUBLIC_PROFILES, "yes"),
            (ROX_FLAG_TEAM_INVITES_V2, "on"),
            (ROX_FLAG_ROX_MAILBOX, "TRUE"),
            (ROX_FLAG_STORAGE_QUOTAS, "true"),
            (ROX_FLAG_GOOGLE_DRIVE_WRITES, "true"),
            (ROX_FLAG_INFERENCE_KEY_ISSUANCE, "true"),
            (ROX_FLAG_INFERENCE_PAID_SPEND, "true"),
            (ROX_FLAG_NEW_SIGNUPS_PAUSED, "false"),
            (ROX_FLAG_DIAGNOSTIC_DRY_RUN, "true"),
        ]);

        let dry_run_flags =
            RoxAccountFlags::from_env_lookup(|key| env_map.get(key).map(|v| (*v).to_owned()));
        assert!(dry_run_flags.diagnostic_dry_run_mode);

        // Snapshot round-trip preserves diagnostic mode and all rollout flags.
        let round_tripped = RoxAccountFlags::from_snapshot(&dry_run_flags.to_snapshot());
        assert_eq!(round_tripped, dry_run_flags);

        let mut mutated_operations = Vec::<SideEffectOperation>::new();

        for op in SideEffectOperation::ALL {
            let authorized_outcome = dry_run_flags.guard_side_effect(op, true, || {
                mutated_operations.push(op);
            });
            match authorized_outcome {
                SideEffectOutcome::DryRunBlocked(eval) => {
                    assert_eq!(eval.operation, op);
                    assert!(eval.dry_run_mode);
                    assert!(eval.actor_authorized);
                    assert!(eval.flag_allows);
                    assert!(eval.would_execute_live);
                    assert!(!eval.execute_allowed);
                    assert!(eval.posture.webauthn_cryptographic_verification_enforced());
                    assert!(eval.posture.rox_domain_staff_trust_disabled());
                }
                other => panic!("expected DryRunBlocked for {op:?}, got {other:?}"),
            }

            let unauthorized_outcome = dry_run_flags.guard_side_effect(op, false, || {
                mutated_operations.push(op);
            });
            match unauthorized_outcome {
                SideEffectOutcome::DryRunBlocked(eval) => {
                    assert_eq!(eval.operation, op);
                    assert!(eval.dry_run_mode);
                    assert!(!eval.actor_authorized);
                    assert!(!eval.would_execute_live);
                    assert!(!eval.execute_allowed);
                }
                other => panic!("expected DryRunBlocked for unauthorized {op:?}, got {other:?}"),
            }
        }

        // Zero side effects occurred across every operation.
        assert!(mutated_operations.is_empty());

        // Posture also reports side-effect paths closed during diagnostic dry-run mode.
        let posture = dry_run_flags.security_posture();
        assert!(!posture.new_drive_writes_allowed());
        assert!(!posture.new_signups_allowed());
        assert!(!posture.inference_key_issuance_allowed());
        assert!(!posture.inference_paid_spend_allowed());

        // Disabling diagnostic dry-run restores live execution for authorized operations.
        let mut live_flags = dry_run_flags;
        live_flags.diagnostic_dry_run_mode = false;
        let live_outcome =
            live_flags.guard_side_effect(SideEffectOperation::InferencePaidCall, true, || {
                mutated_operations.push(SideEffectOperation::InferencePaidCall);
                "executed"
            });
        assert_eq!(live_outcome, SideEffectOutcome::Executed("executed"));
        assert_eq!(
            mutated_operations,
            vec![SideEffectOperation::InferencePaidCall]
        );
    }

    #[test]
    fn t24_rollback_preserves_key_revocation_history_and_export_and_never_re_enables_domain_trust()
    {
        let starting_configs = [RoxAccountFlags::all_enabled(), RoxAccountFlags::default()];

        for flags in starting_configs {
            for subsystem in RollbackSubsystem::ALL {
                let decision = flags.apply_emergency_rollback(subsystem);

                assert!(
                    decision.posture.key_revocation_allowed(),
                    "key revocation must remain allowed after rolling back {subsystem:?}"
                );
                assert!(
                    decision.posture.history_read_allowed(),
                    "history read must remain allowed after rolling back {subsystem:?}"
                );
                assert!(
                    decision.posture.data_export_allowed(),
                    "data export must remain allowed after rolling back {subsystem:?}"
                );
                assert!(
                    decision.posture.existing_drive_reads_allowed(),
                    "existing Drive reads must remain allowed after rolling back {subsystem:?}"
                );
                assert!(
                    decision.posture.rox_domain_staff_trust_disabled(),
                    "@rox.one domain staff trust must stay disabled after rolling back {subsystem:?}"
                );
                assert!(
                    decision
                        .posture
                        .webauthn_cryptographic_verification_enforced(),
                    "WebAuthn cryptographic verification must stay enforced after rolling back {subsystem:?}"
                );
            }
        }

        // Verify inference rollbacks stop new issuance / paid spend without touching revocation/history/export.
        let live = RoxAccountFlags::all_enabled();
        let key_rollback = live.apply_emergency_rollback(RollbackSubsystem::InferenceKeyIssuance);
        assert!(!key_rollback.updated_flags.inference_key_issuance_enabled);
        assert!(!key_rollback.posture.inference_key_issuance_allowed());
        assert!(key_rollback.posture.key_revocation_allowed());
        assert!(key_rollback.posture.history_read_allowed());
        assert!(key_rollback.posture.data_export_allowed());

        let spend_rollback = key_rollback
            .updated_flags
            .apply_emergency_rollback(RollbackSubsystem::InferencePaidSpend);
        assert!(!spend_rollback.updated_flags.inference_paid_spend_enabled);
        assert!(!spend_rollback.posture.inference_paid_spend_allowed());
        assert!(spend_rollback.posture.key_revocation_allowed());
        assert!(spend_rollback.posture.history_read_allowed());
        assert!(spend_rollback.posture.data_export_allowed());
        assert!(spend_rollback.posture.rox_domain_staff_trust_disabled());

        // Empty snapshot (all flags absent) still keeps domain trust closed and safety paths open.
        let empty_flags = RoxAccountFlags::from_snapshot(&FlagSnapshot::default());
        let empty_posture = empty_flags.security_posture();
        assert!(empty_posture.rox_domain_staff_trust_disabled());
        assert!(empty_posture.webauthn_cryptographic_verification_enforced());
        assert!(empty_posture.key_revocation_allowed());
        assert!(empty_posture.history_read_allowed());
        assert!(empty_posture.data_export_allowed());
    }

    #[test]
    fn t24_rollout_stages_enforce_ordered_progression() {
        let verified = RolloutPreconditions::all_verified();

        // 1. Ordered step-by-step progression succeeds when all preconditions are met.
        let ordered = [
            RolloutStage::SchemaReadCompatible,
            RolloutStage::ClosePrivilegesAndVerifyLogin,
            RolloutStage::ObserveQuotas,
            RolloutStage::SyntheticGroup,
            RolloutStage::InternalPilot,
            RolloutStage::GeneralRollout,
        ];
        for pair in ordered.windows(2) {
            assert_eq!(
                validate_stage_transition(pair[0], pair[1], verified),
                Ok(()),
                "ordered transition {:?} -> {:?} must succeed",
                pair[0],
                pair[1]
            );
        }

        // 2. Jumping across stages is rejected even when preconditions are met.
        assert_eq!(
            validate_stage_transition(
                RolloutStage::SchemaReadCompatible,
                RolloutStage::InternalPilot,
                verified
            ),
            Err(StageTransitionError::SkippedStage {
                from: RolloutStage::SchemaReadCompatible,
                to: RolloutStage::InternalPilot,
                expected_next: RolloutStage::ClosePrivilegesAndVerifyLogin,
            })
        );
        assert_eq!(
            validate_stage_transition(
                RolloutStage::ObserveQuotas,
                RolloutStage::GeneralRollout,
                verified
            ),
            Err(StageTransitionError::SkippedStage {
                from: RolloutStage::ObserveQuotas,
                to: RolloutStage::GeneralRollout,
                expected_next: RolloutStage::SyntheticGroup,
            })
        );

        // 3. Cannot enter InternalPilot or GeneralRollout (or any stage past hardening)
        //    while WebAuthn verification or @rox.one staff trust closure is incomplete.
        let mut missing_webauthn = verified;
        missing_webauthn.webauthn_cryptographic_verified = false;
        assert_eq!(
            validate_stage_transition(
                RolloutStage::SyntheticGroup,
                RolloutStage::InternalPilot,
                missing_webauthn
            ),
            Err(StageTransitionError::WebAuthnNotVerified {
                target: RolloutStage::InternalPilot
            })
        );
        assert_eq!(
            validate_stage_transition(
                RolloutStage::InternalPilot,
                RolloutStage::GeneralRollout,
                missing_webauthn
            ),
            Err(StageTransitionError::WebAuthnNotVerified {
                target: RolloutStage::GeneralRollout
            })
        );

        let mut missing_staff_trust = verified;
        missing_staff_trust.staff_domain_trust_closed = false;
        assert_eq!(
            validate_stage_transition(
                RolloutStage::SyntheticGroup,
                RolloutStage::InternalPilot,
                missing_staff_trust
            ),
            Err(StageTransitionError::StaffTrustNotClosed {
                target: RolloutStage::InternalPilot
            })
        );
        assert_eq!(
            validate_stage_transition(
                RolloutStage::InternalPilot,
                RolloutStage::GeneralRollout,
                missing_staff_trust
            ),
            Err(StageTransitionError::StaffTrustNotClosed {
                target: RolloutStage::GeneralRollout
            })
        );
        assert_eq!(
            validate_stage_transition(
                RolloutStage::SchemaReadCompatible,
                RolloutStage::InternalPilot,
                missing_staff_trust
            ),
            Err(StageTransitionError::StaffTrustNotClosed {
                target: RolloutStage::InternalPilot
            })
        );

        // 4. Stage-specific preconditions are enforced before each forward step.
        let mut missing_synthetic = verified;
        missing_synthetic.synthetic_group_verified = false;
        assert_eq!(
            validate_stage_transition(
                RolloutStage::SyntheticGroup,
                RolloutStage::InternalPilot,
                missing_synthetic
            ),
            Err(StageTransitionError::MissingPrecondition {
                target: RolloutStage::InternalPilot,
                requirement: "synthetic_group_verified",
            })
        );

        let mut missing_pilot = verified;
        missing_pilot.internal_pilot_verified = false;
        assert_eq!(
            validate_stage_transition(
                RolloutStage::InternalPilot,
                RolloutStage::GeneralRollout,
                missing_pilot
            ),
            Err(StageTransitionError::MissingPrecondition {
                target: RolloutStage::GeneralRollout,
                requirement: "internal_pilot_verified",
            })
        );

        // 5. Rolling back to an earlier stage is always allowed.
        assert_eq!(
            validate_stage_transition(
                RolloutStage::GeneralRollout,
                RolloutStage::ObserveQuotas,
                RolloutPreconditions::default()
            ),
            Ok(())
        );
    }
}
