//! Ports of the lifecycle.
//!
//! The lifecycle owns [`LifecycleStore`]. Three ports are implemented by other
//! modules of this crate or by other crates:
//!
//! - [`Catalog`]: which releases exist and which a profile may pin. Implemented
//!   over `crates/extension_catalog` (the verified index) and the build's entry
//!   tables.
//! - [`PermissionBroker`]: profile access, policy verdicts, consent redemption and
//!   the grant set. Implemented by `crate::domain::authority` (P4).
//! - [`AuditSink`]: the append-only journal. Implemented by `crate::domain::authority`
//!   (P4).
//!
//! [`ReleaseHost`] is the server side of the built-in packages: activation,
//! health check and settings migration of `crates/extension_packages` modules.
//!
//! Broker and audit methods take the store transaction, so grants, consents and
//! audit rows commit or roll back together with the profile change (contract 8.2
//! rule 4). The Postgres store's transaction type is
//! `crate::outbound::postgres::PgTx`; P4's adapters implement the traits for it.

use std::collections::BTreeSet;
use std::future::Future;

use chrono::{DateTime, Utc};
use extension_manifest::BotTemplate;
use uuid::Uuid;

use super::bot_template::BotOrigin;
use super::models::{
    Actor, AuditEntry, Change, DataRow, DeletedRows, ErrorCode, GrantSnapshot, Install, InstallId,
    InstallSnapshot, Operation, OperationId, PackageId, PartId, PlanDigest, Profile, ProfileAccess,
    ProfileId, ProfileOwner, ReleaseFacts, Settings, UserId, Version,
};

/// Storage of profiles, installs, settings, snapshots, package data and
/// operations. Every method but [`Self::begin`] and [`Self::commit`] runs inside
/// a transaction; dropping a transaction without commit rolls it back.
pub trait LifecycleStore: Send + Sync + 'static {
    /// An open transaction.
    type Tx: Send + 'static;

    /// Open a transaction.
    fn begin(&self) -> impl Future<Output = Result<Self::Tx, PortError>> + Send;

    /// Commit a transaction.
    fn commit(&self, tx: Self::Tx) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Serialize every writer of one profile until the transaction ends
    /// (`pg_advisory_xact_lock`, contract 6.4).
    fn lock_profile(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// A live (not deleted) profile.
    fn profile(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
    ) -> impl Future<Output = Result<Option<Profile>, PortError>> + Send;

    /// The default live profile of an owner.
    fn default_profile(
        &self,
        tx: &mut Self::Tx,
        owner: &ProfileOwner,
    ) -> impl Future<Output = Result<Option<Profile>, PortError>> + Send;

    /// Insert a profile. When `profile.is_default` and the owner already has a
    /// default, insert nothing and return the existing one (CS-02).
    fn insert_profile(
        &self,
        tx: &mut Self::Tx,
        profile: &Profile,
    ) -> impl Future<Output = Result<Profile, PortError>> + Send;

    /// Add 1 to the revision when it still equals `expected`. `false` when it moved.
    fn bump_profile_revision(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
        expected: u64,
    ) -> impl Future<Output = Result<bool, PortError>> + Send;

    /// The profile a user's sessions use, if one was selected.
    fn selected_profile(
        &self,
        tx: &mut Self::Tx,
        user_id: &UserId,
    ) -> impl Future<Output = Result<Option<ProfileId>, PortError>> + Send;

    /// Select a profile for every session of the user.
    fn select_profile(
        &self,
        tx: &mut Self::Tx,
        user_id: &UserId,
        profile_id: ProfileId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// The live install of a package in a profile; tombstones excluded.
    fn live_install(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> impl Future<Output = Result<Option<Install>, PortError>> + Send;

    /// Live installs of a profile, by package id.
    fn live_installs(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
    ) -> impl Future<Output = Result<Vec<Install>, PortError>> + Send;

    /// Insert a new install row.
    fn insert_install(
        &self,
        tx: &mut Self::Tx,
        install: &Install,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Write `install` when the stored revision equals `expected_revision`;
    /// the stored revision becomes `install.revision`. `false` when it moved.
    fn update_install(
        &self,
        tx: &mut Self::Tx,
        install: &Install,
        expected_revision: u64,
    ) -> impl Future<Output = Result<bool, PortError>> + Send;

    /// Settings of an install.
    fn settings(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<Option<Settings>, PortError>> + Send;

    /// Insert or replace settings of an install.
    fn put_settings(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
        settings: &Settings,
        user_id: &UserId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Insert a snapshot.
    fn insert_snapshot(
        &self,
        tx: &mut Self::Tx,
        snapshot: &InstallSnapshot,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// The newest snapshot of an install.
    fn latest_snapshot(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<Option<InstallSnapshot>, PortError>> + Send;

    /// Package data of `(profile_id, package_id)`, every audience.
    fn data_rows(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> impl Future<Output = Result<Vec<DataRow>, PortError>> + Send;

    /// Replace every package data row of `(profile_id, package_id)` with `rows`.
    fn replace_data(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
        package_id: &PackageId,
        rows: &[DataRow],
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Replace the data snapshot of an install with `rows` (one kept per install).
    fn replace_data_snapshot(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
        rows: &[DataRow],
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// The data snapshot of an install.
    fn data_snapshot(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<Vec<DataRow>, PortError>> + Send;

    /// Delete the data snapshot of an install.
    fn delete_data_snapshot(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Insert an operation row.
    fn insert_operation(
        &self,
        tx: &mut Self::Tx,
        operation: &Operation,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// An operation row, locked for update.
    fn operation(
        &self,
        tx: &mut Self::Tx,
        operation_id: OperationId,
    ) -> impl Future<Output = Result<Option<Operation>, PortError>> + Send;

    /// Write phase, outcome and timestamps of an operation.
    fn update_operation(
        &self,
        tx: &mut Self::Tx,
        operation: &Operation,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Operations in phase `confirmed` claimed before `claimed_before`, at most `limit`.
    fn stale_confirmed(
        &self,
        tx: &mut Self::Tx,
        claimed_before: DateTime<Utc>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Operation>, PortError>> + Send;

    /// The open temporary-enable row of an install, if any.
    fn open_temporary(
        &self,
        tx: &mut Self::Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<Option<TemporaryEnable>, PortError>> + Send;

    /// Close every open row of `row.install_id` at `row.created_at`, then insert `row`.
    fn arm_temporary(
        &self,
        tx: &mut Self::Tx,
        row: &TemporaryEnable,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Close one row at `at`.
    fn close_temporary(
        &self,
        tx: &mut Self::Tx,
        id: Uuid,
        at: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Open rows whose `expires_at` is at or before `now`, oldest first, at most `limit`. Reads, locks nothing.
    fn due_temporary(
        &self,
        tx: &mut Self::Tx,
        now: DateTime<Utc>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<TemporaryEnable>, PortError>> + Send;

    /// Lock one open, due row for this transaction. `None` when it is closed, not due, or another
    /// replica holds it (`FOR UPDATE SKIP LOCKED`).
    fn claim_temporary(
        &self,
        tx: &mut Self::Tx,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<TemporaryEnable>, PortError>> + Send;

    /// Record the template a new bot came from.
    fn insert_bot_origin(
        &self,
        tx: &mut Self::Tx,
        origin: &BotOrigin,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// The user's bots made from templates, oldest first. Locks nothing.
    fn bot_origins(
        &self,
        tx: &mut Self::Tx,
        user_id: &UserId,
    ) -> impl Future<Output = Result<Vec<BotOrigin>, PortError>> + Send;

    /// Serialize the user's installs of bot templates, from any of their profiles, until the transaction ends.
    fn lock_bot_installs(
        &self,
        tx: &mut Self::Tx,
        user_id: &UserId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// One bot's origin, locked for update, when the bot is the user's.
    fn bot_origin(
        &self,
        tx: &mut Self::Tx,
        user_id: &UserId,
        bot_id: Uuid,
    ) -> impl Future<Output = Result<Option<BotOrigin>, PortError>> + Send;

    /// Write the version and digests of an origin.
    fn update_bot_origin(
        &self,
        tx: &mut Self::Tx,
        origin: &BotOrigin,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Forget where a bot came from.
    fn delete_bot_origin(
        &self,
        tx: &mut Self::Tx,
        bot_id: Uuid,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}

pub use super::models::PortError;
pub use super::service::temporary::TemporaryEnable;

/// Package data removal and the plan retention sweep. A separate port so a store that keeps no package data
/// needs no stub; the Postgres store implements it.
pub trait PackageDataStore: LifecycleStore {
    /// Delete the package data of `(profile_id, package_id)` and the snapshots of every install of that package
    /// in the profile, tombstones included. Touches nothing outside the extension tables.
    fn delete_package_data(
        &self,
        tx: &mut Self::Tx,
        profile_id: ProfileId,
        package_id: &PackageId,
    ) -> impl Future<Output = Result<DeletedRows, PortError>> + Send;

    /// Delete operation rows and their consents: plans never applied that expired before
    /// `planned_expired_before`, and terminal operations settled before `settled_before`. At most `limit`.
    /// Never a `confirmed` row. Returns the number deleted.
    fn purge_operations(
        &self,
        planned_expired_before: DateTime<Utc>,
        settled_before: DateTime<Utc>,
        limit: u32,
    ) -> impl Future<Output = Result<u64, PortError>> + Send;
}

/// Which releases exist and which a profile may pin.
pub trait Catalog: Send + Sync + 'static {
    /// The sequence of the verified index in force. A plan records it; apply
    /// refuses with `plan_stale` when it moved.
    fn sequence(&self) -> impl Future<Output = Result<u64, PortError>> + Send;

    /// The current release of a package in this build: what install and update pin.
    /// `None` when the package is unknown.
    fn current(
        &self,
        package_id: &PackageId,
    ) -> impl Future<Output = Result<Option<ReleaseFacts>, PortError>> + Send;

    /// One release, current or previous. `None` when unknown to the index.
    fn release(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> impl Future<Output = Result<Option<ReleaseFacts>, PortError>> + Send;

    /// How many `panel` contributions with `placement: rail` a release declares.
    /// A catalog that does not know answers 0, and the rail limit does not
    /// count that release.
    fn rail_panels(
        &self,
        _package_id: &PackageId,
        _version: &Version,
    ) -> impl Future<Output = Result<u32, PortError>> + Send {
        std::future::ready(Ok(0))
    }

    /// The bot template a release carries, if it is one.
    fn bot_template(
        &self,
        package_id: &PackageId,
        version: &Version,
    ) -> impl Future<Output = Result<Option<BotTemplate>, PortError>> + Send;
}

/// One activation request of a release's server module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    /// Install.
    pub install_id: InstallId,
    /// Profile.
    pub profile_id: ProfileId,
    /// Package.
    pub package_id: PackageId,
    /// Pinned version after the change.
    pub version: Version,
    /// Generation after the change; registrations of it are not routed before commit.
    pub generation: u64,
    /// Parts on; `None` is every part.
    pub parts: Option<BTreeSet<PartId>>,
}

/// The server side of the built-in packages (`crates/extension_packages`, passed in
/// as `SERVER_ENTRIES` by the composing service).
pub trait ReleaseHost: Send + Sync + 'static {
    /// Run the activation hook of the pinned release and the host health check:
    /// every declared entry resolves, every declared handler exists. Errors are
    /// `activation_failed`, `health_check_failed`, `handler_missing` or
    /// `entry_missing`. Must not route anything: routing follows the committed
    /// generation.
    fn activate(
        &self,
        activation: &Activation,
    ) -> impl Future<Output = Result<(), ErrorCode>> + Send;

    /// Drop in-process state of a generation after its replacement committed.
    /// Registrations are derived from the committed rows, so this cannot fail.
    fn deactivate(&self, install_id: InstallId, generation: u64)
    -> impl Future<Output = ()> + Send;

    /// Check settings against the release's settings schema: `schema_invalid` or
    /// `invalid_input` on failure.
    fn validate_settings(
        &self,
        release: &ReleaseFacts,
        value: &serde_json::Value,
    ) -> Result<(), ErrorCode>;

    /// Migrate settings from one release's schema to another's.
    fn migrate_settings(
        &self,
        from: &ReleaseFacts,
        to: &ReleaseFacts,
        settings: &Settings,
    ) -> Result<serde_json::Value, ErrorCode>;
}

/// One change as the broker reviews it.
#[derive(Debug, Clone, Copy)]
pub struct ChangeReview<'a> {
    /// Acting principal.
    pub actor: &'a Actor,
    /// Target profile.
    pub profile: &'a Profile,
    /// The change.
    pub change: &'a Change,
    /// The live install before the change, if any.
    pub install: Option<&'a Install>,
    /// The release pinned before the change, if any.
    pub from: Option<&'a ReleaseFacts>,
    /// The release pinned after the change, if any.
    pub to: Option<&'a ReleaseFacts>,
}

/// The broker's verdict on one change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeVerdict {
    /// `None` allows; a code refuses (`policy_denied`, `forbidden`, `capability_unavailable`).
    pub denied: Option<ErrorCode>,
    /// Whether apply needs a consent row for the plan digest: widening
    /// permissions, a grant, a missing required grant, a new publisher.
    pub consent_required: bool,
    /// The permission diff shown in the plan; ids and capability names only.
    pub permission_diff: serde_json::Value,
}

/// A consent redemption at apply time.
#[derive(Debug, Clone, Copy)]
pub struct ConsentRedemption<'a> {
    /// Acting principal.
    pub actor: &'a Actor,
    /// The plan.
    pub operation_id: OperationId,
    /// Digest the consent must match.
    pub digest: &'a PlanDigest,
    /// Target profile.
    pub profile_id: ProfileId,
    /// The changes with the install each lands on (new installs included).
    pub targets: &'a [(Change, InstallId, Version)],
}

/// Result of a consent redemption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsentState {
    /// Consent row found, unused and not expired; it is now used and the grants
    /// of the plan are written in the same transaction.
    Redeemed,
    /// No matching row. For a program, `review_id` names the review a person
    /// answers in the app.
    Missing {
        /// Review opened for a program; `None` for a person.
        review_id: Option<Uuid>,
    },
    /// A consent row exists but does not match the plan bound by the digest: a stale digest, another
    /// profile, or a grant set that is not equal to the plan's. Nothing is written; apply refuses with `code`.
    Rejected {
        /// `plan_stale`, `consent_missing` or `not_found`.
        code: ErrorCode,
    },
}

/// Profile access, policy, consent and grants. Implemented by
/// `crate::domain::authority` (P4).
pub trait PermissionBroker<Tx: Send>: Send + Sync + 'static {
    /// What the actor may do with a profile of this owner. Personal profiles:
    /// the owner manages. Team profiles: `Admin` and `Owner` manage, members read.
    fn profile_access(
        &self,
        tx: &mut Tx,
        actor: &Actor,
        owner: &ProfileOwner,
    ) -> impl Future<Output = Result<ProfileAccess, PortError>> + Send;

    /// Policy verdict and permission diff of one change. Writes nothing.
    fn review_change(
        &self,
        tx: &mut Tx,
        review: ChangeReview<'_>,
    ) -> impl Future<Output = Result<ChangeVerdict, PortError>> + Send;

    /// Find the consent for the digest, mark it used and write the plan's grants.
    fn redeem_consent(
        &self,
        tx: &mut Tx,
        redemption: ConsentRedemption<'_>,
    ) -> impl Future<Output = Result<ConsentState, PortError>> + Send;

    /// The current grant set of an install.
    fn grant_snapshot(
        &self,
        tx: &mut Tx,
        install_id: InstallId,
    ) -> impl Future<Output = Result<GrantSnapshot, PortError>> + Send;

    /// Make the grant set equal `snapshot`: grants not in it get `revoked_at`,
    /// revoked grants in it are not revived (a new grant row is written instead,
    /// tagged with `operation_id`). Adds 1 to the authority epoch when any grant
    /// was revoked.
    fn restore_grants(
        &self,
        tx: &mut Tx,
        install_id: InstallId,
        snapshot: &GrantSnapshot,
        operation_id: OperationId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;

    /// Revoke every grant of an install and add 1 to its authority epoch (remove).
    fn revoke_install(
        &self,
        tx: &mut Tx,
        install_id: InstallId,
        operation_id: OperationId,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}

/// The append-only audit journal. Implemented by `crate::domain::authority` (P4).
pub trait AuditSink<Tx: Send>: Send + Sync + 'static {
    /// Append one row in the transaction.
    fn record(
        &self,
        tx: &mut Tx,
        entry: &AuditEntry,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}

/// Wall clock.
pub trait Clock: Send + Sync + 'static {
    /// Now.
    fn now(&self) -> DateTime<Utc>;
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}
