//! Immutable `account_id` identity layer and managed `staff_roles` loader (RX-01).
//!
//! Separates the durable human/account resource owner (`accounts.id`) from
//! mutable login identifiers (`User.id = "macro|<email>"`) and `rox_user.id`
//! so recovery, login email changes, and extra mailbox bindings never split or
//! reassign resources, and never merge two distinct people.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, Pool, Postgres, Row};
use uuid::Uuid;

/// Lifecycle state of an immutable Rox account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountStatus {
    /// Registration started, passkey / activation not yet completed.
    Pending,
    /// Passkey verified and account activated.
    Active,
    /// Temporarily suspended by operator.
    Suspended,
    /// Permanently closed.
    Closed,
}

impl AccountStatus {
    /// Database text representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Closed => "closed",
        }
    }

    /// Parses a database status value.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Principal category to ensure humans, profiles, mailboxes, Teams, legacy
/// Organizations, service agents, and billing payers are never conflated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrincipalKind {
    /// Immutable human account (`accounts.id`).
    HumanAccount,
    /// Login profile (`User.id = macro|<email>`).
    LoginProfile,
    /// Issued `@rox.one` mailbox address (never a separate account).
    IssuedMailbox,
    /// User-created `Team` (UUID).
    Team,
    /// Legacy `Organization` (integer id).
    LegacyOrganization,
    /// Service / teammate agent (`User.isAgent = true`).
    ServiceAgent,
    /// External billing payer (Stripe customer id).
    ExternalPayer,
}

/// Durable account record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRecord {
    /// Immutable UUID owning all personal resources.
    pub id: Uuid,
    /// Account lifecycle state.
    pub status: AccountStatus,
    /// Plan tier (e.g. `rox_pilot`).
    pub plan_tier: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Activation timestamp (only set after RX-02/RX-04 completion).
    pub activated_at: Option<DateTime<Utc>>,
}

/// Ensures an immutable `accounts` row and `account_user_links` binding exist
/// inside the caller's transaction/connection without mutating existing resource ownership.
pub async fn ensure_account_link_in_tx(
    conn: &mut PgConnection,
    rox_user_id: Uuid,
    user_profile_id: &str,
    status: AccountStatus,
    is_primary: bool,
) -> anyhow::Result<Uuid> {
    ensure_account_for_profile_in_tx(
        conn,
        rox_user_id,
        user_profile_id,
        status,
        is_primary,
        false,
    )
    .await
}

/// Ensures an immutable account and profile link exist for either a human or an
/// agent profile, and initializes the account-state contract and desired
/// resource set for that kind of account.
pub async fn ensure_account_for_profile_in_tx(
    conn: &mut PgConnection,
    rox_user_id: Uuid,
    user_profile_id: &str,
    status: AccountStatus,
    is_primary: bool,
    is_agent: bool,
) -> anyhow::Result<Uuid> {
    if let Some(existing_account_id) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE rox_user_id = $1 OR user_profile_id = $2
        ORDER BY (user_profile_id = $2) DESC, created_at ASC
        LIMIT 1
        "#,
    )
    .bind(rox_user_id)
    .bind(user_profile_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        // `rox_user_id` is unique in `account_user_links`; a second profile for
        // the same rox_user links by profile id while the first keeps the
        // legacy rox_user binding.
        sqlx::query(
            r#"
            INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
            VALUES (
                $1,
                CASE
                    WHEN EXISTS (SELECT 1 FROM account_user_links WHERE rox_user_id = $2)
                    THEN NULL
                    ELSE $2
                END,
                $3,
                $4
            )
            ON CONFLICT (account_id, user_profile_id) DO NOTHING
            "#,
        )
        .bind(existing_account_id)
        .bind(rox_user_id)
        .bind(user_profile_id)
        .bind(is_primary)
        .execute(&mut *conn)
        .await?;

        ensure_account_contract_in_tx(conn, existing_account_id, is_agent).await?;
        return Ok(existing_account_id);
    }

    let account_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO accounts (id, status, plan_tier)
        VALUES ($1, $2, 'rox_pilot')
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .bind(status.as_str())
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (account_id, user_profile_id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .bind(rox_user_id)
    .bind(user_profile_id)
    .bind(is_primary)
    .execute(&mut *conn)
    .await?;

    ensure_account_contract_in_tx(conn, account_id, is_agent).await?;
    Ok(account_id)
}

/// Ensures the persisted account-state contract and canonical desired
/// resources exist for an immutable account.
pub async fn ensure_account_contract_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    is_agent: bool,
) -> Result<i64, sqlx::Error> {
    let exists =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $1)")
            .bind(account_id)
            .fetch_one(&mut *conn)
            .await?;
    if !exists {
        return Err(sqlx::Error::RowNotFound);
    }

    sqlx::query(
        r#"
        INSERT INTO account_contracts (account_id)
        VALUES ($1)
        ON CONFLICT (account_id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .execute(&mut *conn)
    .await?;

    let templates: &[(&str, &str, bool, &str)] = if is_agent {
        &[
            ("quota", "personal", true, r#"{"scope":"personal"}"#),
            (
                "inference_key",
                "default",
                true,
                r#"{"class":"internal","slot":"default"}"#,
            ),
            (
                "application_key",
                "default",
                false,
                r#"{"class":"application"}"#,
            ),
        ]
    } else {
        &[
            ("mailbox", "primary", true, r#"{"suffix":"@rox.one"}"#),
            ("calendar", "personal", true, r#"{"scope":"personal"}"#),
            ("drive_folder", "personal", true, r#"{"scope":"personal"}"#),
            ("quota", "personal", true, r#"{"scope":"personal"}"#),
            (
                "inference_key",
                "default",
                true,
                r#"{"class":"internal","slot":"default"}"#,
            ),
            ("starter_content", "default", false, r#"{}"#),
            ("starter_channel", "default", false, r#"{}"#),
        ]
    };

    for &(resource_kind, slot, required, spec) in templates {
        sqlx::query(
            r#"
            INSERT INTO account_desired_resources (
                account_id, resource_kind, slot, required, spec
            )
            VALUES ($1, $2, $3, $4, $5::jsonb)
            ON CONFLICT (account_id, resource_kind, slot) DO NOTHING
            "#,
        )
        .bind(account_id)
        .bind(resource_kind)
        .bind(slot)
        .bind(required)
        .bind(spec)
        .execute(&mut *conn)
        .await?;
    }

    sqlx::query_scalar::<_, i64>(
        "SELECT contract_version FROM account_contracts WHERE account_id = $1",
    )
    .bind(account_id)
    .fetch_one(&mut *conn)
    .await
}

/// Resolves the immutable `account_id` for a `User.id` (`macro|<email>`).
pub async fn resolve_account_id_by_profile(
    db: &Pool<Postgres>,
    user_profile_id: &str,
) -> anyhow::Result<Option<Uuid>> {
    let row = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE user_profile_id = $1
        "#,
    )
    .bind(user_profile_id)
    .fetch_optional(db)
    .await?;

    Ok(row)
}

/// Resolves the immutable `account_id` for a `rox_user.id`.
pub async fn resolve_account_id_by_rox_user(
    db: &Pool<Postgres>,
    rox_user_id: Uuid,
) -> anyhow::Result<Option<Uuid>> {
    let row = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE rox_user_id = $1
        "#,
    )
    .bind(rox_user_id)
    .fetch_optional(db)
    .await?;

    Ok(row)
}

/// Updates a user's `rox_user_id` or `user_profile_id` during recovery/login change
/// while strictly preserving the same immutable `account_id`.
///
/// Refuses to merge two distinct accounts if the target `new_profile_id` or
/// `new_rox_user_id` already belongs to a different `account_id`.
pub async fn relink_preserving_account(
    db: &Pool<Postgres>,
    account_id: Uuid,
    new_rox_user_id: Option<Uuid>,
    old_profile_id: &str,
    new_profile_id: &str,
) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;

    if let Some(other) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE user_profile_id = $1 AND account_id <> $2
        "#,
    )
    .bind(new_profile_id)
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?
    {
        anyhow::bail!(
            "refusing to merge distinct accounts: profile already linked to account {other}"
        );
    }

    if let Some(new_muid) = new_rox_user_id
        && let Some(other) = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT account_id
            FROM account_user_links
            WHERE rox_user_id = $1 AND account_id <> $2
            "#,
        )
        .bind(new_muid)
        .bind(account_id)
        .fetch_optional(&mut *tx)
        .await?
    {
        anyhow::bail!(
            "refusing to merge distinct accounts: rox_user_id already linked to account {other}"
        );
    }

    sqlx::query(
        r#"
        UPDATE account_user_links
        SET user_profile_id = $1,
            rox_user_id = COALESCE($2, rox_user_id)
        WHERE account_id = $3 AND user_profile_id = $4
        "#,
    )
    .bind(new_profile_id)
    .bind(new_rox_user_id)
    .bind(account_id)
    .bind(old_profile_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Loads all active (non-revoked) staff user profile IDs from `staff_roles` joined
/// with `account_user_links`, and updates the in-process `rox_user_id::staff` registry.
pub async fn sync_staff_registry_from_db(db: &Pool<Postgres>) -> anyhow::Result<usize> {
    let rows = sqlx::query(
        r#"
        SELECT l.user_profile_id
        FROM staff_roles sr
        INNER JOIN account_user_links l ON l.account_id = sr.account_id
        INNER JOIN accounts a ON a.id = sr.account_id
        WHERE sr.revoked_at IS NULL
          AND a.status = 'active'
          AND l.user_profile_id IS NOT NULL
        "#,
    )
    .fetch_all(db)
    .await?;

    let mut staff_ids = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(profile_id) = row.try_get::<String, _>("user_profile_id") {
            staff_ids.push(profile_id);
        }
    }

    let count = staff_ids.len();
    rox_user_id::staff::sync_staff_user_ids(&staff_ids);
    Ok(count)
}

/// Pure in-memory identity binder for deterministic unit tests and domain invariants (T02).
///
/// Mirrors the PostgreSQL uniqueness and non-merging constraints of `accounts` +
/// `account_user_links` + `staff_roles`.
#[derive(Clone, Debug, Default)]
pub struct AccountIdentityModel {
    accounts: HashMap<Uuid, AccountStatus>,
    profile_to_account: HashMap<String, Uuid>,
    rox_user_to_account: HashMap<Uuid, Uuid>,
    agent_profiles: HashSet<String>,
    issued_mailboxes: HashMap<String, Uuid>,
    staff_accounts: HashSet<Uuid>,
}

/// Error returned when an identity binding violates RX-01 invariants.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AccountIdentityError {
    /// Refused to merge two distinct people's accounts.
    #[error("cannot merge distinct accounts")]
    AccountMergeForbidden,
    /// Issued `@rox.one` mailbox address cannot register a second account.
    #[error("issued @rox.one address cannot create a separate account")]
    IssuedMailboxCannotCreateAccount,
    /// Target account does not exist.
    #[error("account not found")]
    AccountNotFound,
}

impl AccountIdentityModel {
    /// Creates a new human account with an immutable `account_id`, linked to its
    /// initial external login email and `rox_user_id`.
    pub fn register_human_account(
        &mut self,
        rox_user_id: Uuid,
        external_login_email: &str,
    ) -> Result<Uuid, AccountIdentityError> {
        let normalized = external_login_email.trim().to_ascii_lowercase();
        if let Some((_, domain)) = normalized.rsplit_once('@')
            && domain.eq_ignore_ascii_case(rox_user_id::handle::ROX_MAIL_DOMAIN)
        {
            return Err(AccountIdentityError::IssuedMailboxCannotCreateAccount);
        }
        let profile_id = format!("macro|{normalized}");
        if self.profile_to_account.contains_key(&profile_id)
            || self.rox_user_to_account.contains_key(&rox_user_id)
        {
            return Err(AccountIdentityError::AccountMergeForbidden);
        }

        let account_id = Uuid::now_v7();
        self.accounts.insert(account_id, AccountStatus::Pending);
        self.profile_to_account.insert(profile_id, account_id);
        self.rox_user_to_account.insert(rox_user_id, account_id);
        Ok(account_id)
    }

    /// Binds an issued `@rox.one` mailbox address to an existing account without
    /// changing its external verified login email or creating a second account.
    pub fn bind_issued_mailbox(
        &mut self,
        account_id: Uuid,
        handle: &str,
    ) -> Result<String, AccountIdentityError> {
        if !self.accounts.contains_key(&account_id) {
            return Err(AccountIdentityError::AccountNotFound);
        }
        let address = format!(
            "{}@{}",
            handle.to_ascii_lowercase(),
            rox_user_id::handle::ROX_MAIL_DOMAIN
        );
        if let Some(&existing_owner) = self.issued_mailboxes.get(&address)
            && existing_owner != account_id
        {
            return Err(AccountIdentityError::AccountMergeForbidden);
        }
        self.issued_mailboxes.insert(address.clone(), account_id);
        Ok(address)
    }

    /// Re-links a changed `rox_user_id` and/or login email during recovery while
    /// preserving the exact same immutable `account_id`.
    pub fn relink_after_recovery(
        &mut self,
        account_id: Uuid,
        old_profile_id: &str,
        new_rox_user_id: Uuid,
        new_login_email: &str,
    ) -> Result<(), AccountIdentityError> {
        if !self.accounts.contains_key(&account_id) {
            return Err(AccountIdentityError::AccountNotFound);
        }
        let new_profile_id = format!("macro|{}", new_login_email.trim().to_ascii_lowercase());
        if let Some(&other) = self.profile_to_account.get(&new_profile_id)
            && other != account_id
        {
            return Err(AccountIdentityError::AccountMergeForbidden);
        }
        if let Some(&other) = self.rox_user_to_account.get(&new_rox_user_id)
            && other != account_id
        {
            return Err(AccountIdentityError::AccountMergeForbidden);
        }

        self.profile_to_account.remove(old_profile_id);
        self.profile_to_account.insert(new_profile_id, account_id);
        self.rox_user_to_account.insert(new_rox_user_id, account_id);
        Ok(())
    }

    /// Registers a service agent profile separately from human accounts.
    pub fn register_service_agent(&mut self, agent_profile_id: &str) {
        self.agent_profiles
            .insert(agent_profile_id.to_ascii_lowercase());
    }

    /// Grants managed staff role to an immutable account.
    pub fn grant_staff(&mut self, account_id: Uuid) -> Result<(), AccountIdentityError> {
        if !self.accounts.contains_key(&account_id) {
            return Err(AccountIdentityError::AccountNotFound);
        }
        self.staff_accounts.insert(account_id);
        Ok(())
    }

    /// Checks whether a profile belongs to a managed staff account.
    pub fn is_staff_profile(&self, profile_id: &str) -> bool {
        let normalized = profile_id.to_ascii_lowercase();
        if self.agent_profiles.contains(&normalized) {
            return false;
        }
        self.profile_to_account
            .get(&normalized)
            .is_some_and(|account_id| self.staff_accounts.contains(account_id))
    }

    /// Resolves the immutable `account_id` for a profile.
    pub fn account_of_profile(&self, profile_id: &str) -> Option<Uuid> {
        self.profile_to_account
            .get(&profile_id.to_ascii_lowercase())
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user::organization::organization_match_candidates;

    #[test]
    fn t02_immutable_account_survives_recovery_and_login_change_without_merging() {
        let mut model = AccountIdentityModel::default();
        let initial_muid = Uuid::new_v4();
        let alice = model
            .register_human_account(initial_muid, "alice@external.example")
            .expect("alice registers with external email");

        let bob_muid = Uuid::new_v4();
        let bob = model
            .register_human_account(bob_muid, "bob@external.example")
            .expect("bob registers");
        assert_ne!(alice, bob);

        // Binding an issued @rox.one address preserves external login and never grants staff.
        let mailbox = model
            .bind_issued_mailbox(alice, "alice")
            .expect("bind mailbox");
        assert_eq!(mailbox, "alice@rox.one");
        assert!(!model.is_staff_profile("macro|alice@external.example"));
        assert!(!model.is_staff_profile("macro|alice@rox.one"));
        assert!(!model.is_staff_profile("macro|alice+vip@rox.one"));

        // An issued @rox.one address or plus-alias cannot register a second account.
        assert_eq!(
            model.register_human_account(Uuid::new_v4(), "alice@rox.one"),
            Err(AccountIdentityError::IssuedMailboxCannotCreateAccount)
        );
        assert_eq!(
            model.register_human_account(Uuid::new_v4(), "alice+second@rox.one"),
            Err(AccountIdentityError::IssuedMailboxCannotCreateAccount)
        );

        // Recovery changes rox_user_id and login email, keeping the same immutable account_id.
        let recovered_muid = Uuid::new_v4();
        model
            .relink_after_recovery(
                alice,
                "macro|alice@external.example",
                recovered_muid,
                "alice.new@external.example",
            )
            .expect("relink preserves account");
        assert_eq!(
            model.account_of_profile("macro|alice.new@external.example"),
            Some(alice)
        );

        // Refuses to merge Alice into Bob's account.
        assert_eq!(
            model.relink_after_recovery(
                alice,
                "macro|alice.new@external.example",
                Uuid::new_v4(),
                "bob@external.example",
            ),
            Err(AccountIdentityError::AccountMergeForbidden)
        );

        // Managed staff role works for verified staff account and survives recovery,
        // while agents never inherit staff privileges.
        model.grant_staff(alice).expect("grant staff");
        assert!(model.is_staff_profile("macro|alice.new@external.example"));
        assert!(!model.is_staff_profile("macro|bob@external.example"));

        model.register_service_agent("macro|bot@agents.macro.invalid");
        assert!(!model.is_staff_profile("macro|bot@agents.macro.invalid"));
    }

    #[test]
    fn t02_organization_auto_join_never_matches_issued_rox_domain() {
        assert_eq!(
            organization_match_candidates("alice@rox.one"),
            vec!["alice@rox.one".to_string()]
        );
        assert_eq!(
            organization_match_candidates("alice+tag@ROX.ONE"),
            vec!["alice+tag@rox.one".to_string()]
        );
        assert_eq!(
            organization_match_candidates("alice@acme.example"),
            vec!["alice@acme.example".to_string(), "acme.example".to_string()]
        );
    }
}
