//! Grants, consents, team policies and revocations in Postgres.

use crate::domain::authority::capability::{Capability, Scope, Validity};
use crate::domain::authority::ids::{
    ConsentId, GrantId, InstallId, LeaseId, OperationId, PackageId, PlanDigest, ProfileId, TeamId,
};
use crate::domain::authority::model::{
    Audience, AuthorityError, Grant, GrantRequest, GrantSnapshot, PlannedGrant, PolicyEffect,
    RevokeCommit, TeamPolicy, canonical_grant_set, planned_grants,
};
use crate::domain::authority::ports::AuthorityStore;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool};

/// One adapter over the host's pool. Implements `AuthorityStore`, `LeaseStore` and `AuthorityAudit`.
#[derive(Clone)]
pub struct PgAuthority {
    pub(super) pool: PgPool,
}

impl PgAuthority {
    /// Use the host's pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Transaction-scoped consent redemption deriving grants and `install_id` from `extension_operations.plan`
    /// inside the caller's transaction and verifying every target `install_id` belongs to `consent.profile_id`.
    ///
    /// # Errors
    ///
    /// A [`ConsentRefusal`] naming the failed check; `host_unavailable` for a storage failure.
    pub async fn consume_consent_and_grant_in(
        conn: &mut PgConnection,
        redemption: &Redemption<'_>,
    ) -> Result<Vec<Grant>, ConsentRefusal> {
        Self::redeem_consent_in(conn, redemption).await
    }

    /// Redeem the consent of a plan inside a transaction the caller owns, and write the plan's grants.
    ///
    /// The grants come from the stored plan bound by `digest`, never from the caller. The redemption fails closed
    /// unless all of these hold: the stored plan's digest equals `digest` and recomputes to it; the plan, the
    /// consent row and `redemption.profile` name the same profile; the consent row's digest equals `digest`; the
    /// consent row's grant set equals the plan's grant set (a superset, a subset, or another package's grants
    /// refuse); every planned package lands on an install of that profile. On a refusal nothing is written; the
    /// caller rolls back and journals the denial with [`Self::journal_consent_denial`].
    ///
    /// The lifecycle `apply` calls this in the same transaction as the profile change, so grants and the profile
    /// change commit together.
    ///
    /// # Errors
    ///
    /// A [`ConsentRefusal`] naming the failed check; `host_unavailable` for a storage failure.
    pub async fn redeem_consent_in(
        conn: &mut PgConnection,
        redemption: &Redemption<'_>,
    ) -> Result<Vec<Grant>, ConsentRefusal> {
        let operation = redemption.operation;
        let digest = redemption.digest;
        let at = redemption.at;

        // 1. The plan bound by the digest.
        let plan_row = sqlx::query!(
            r#"SELECT profile_id, plan_digest, plan FROM extension_operations WHERE operation_id = $1"#,
            operation.0
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(ConsentRefusal::storage)?
        .ok_or(ConsentRefusal::new(
            AuthorityError::NotFound,
            ConsentCheck::NoPlan,
        ))?;
        if plan_row.plan_digest != digest.as_str() {
            return Err(ConsentRefusal::new(
                AuthorityError::PlanStale,
                ConsentCheck::StaleDigest,
            ));
        }
        let plan: crate::domain::models::Plan = plan_row
            .plan
            .and_then(|value| serde_json::from_value(value).ok())
            .ok_or(ConsentRefusal::new(
                AuthorityError::PlanStale,
                ConsentCheck::PlanUnreadable,
            ))?;
        // A plan row whose body no longer hashes to its digest is treated as stale, never trusted.
        if plan.digest != *digest || plan.recompute_digest() != *digest {
            return Err(ConsentRefusal::new(
                AuthorityError::PlanStale,
                ConsentCheck::PlanUnreadable,
            ));
        }
        let profile = redemption.profile.unwrap_or(ProfileId(plan_row.profile_id));
        if plan_row.profile_id != profile.0 || plan.profile_id != profile {
            return Err(ConsentRefusal::new(
                AuthorityError::NotFound,
                ConsentCheck::OtherProfile,
            ));
        }
        let planned = planned_grants(&plan).map_err(|_| {
            ConsentRefusal::new(AuthorityError::PlanStale, ConsentCheck::PlanUnreadable)
        })?;
        if let Some(expected) = redemption.expected
            && canonical_grant_set(expected) != canonical_grant_set(&planned)
        {
            return Err(ConsentRefusal::new(
                AuthorityError::ConsentMissing,
                ConsentCheck::CallerGrantsDiffer,
            ));
        }

        // 2. One unused, unexpired consent of the operation. A row with the matching digest comes first; any other
        //    row found means the person consented to another version of the plan.
        let consent = sqlx::query!(
            r#"SELECT id, plan_digest, profile_id, granted_by, grants FROM extension_consents
               WHERE operation_id = $1 AND used_at IS NULL AND expires_at > $2
               ORDER BY (plan_digest = $3) DESC, granted_at
               LIMIT 1
               FOR UPDATE"#,
            operation.0,
            at,
            digest.as_str()
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(ConsentRefusal::storage)?
        .ok_or(ConsentRefusal::new(
            AuthorityError::ConsentMissing,
            ConsentCheck::NoConsent,
        ))?;
        if consent.plan_digest != digest.as_str() {
            return Err(ConsentRefusal::new(
                AuthorityError::PlanStale,
                ConsentCheck::StaleDigest,
            ));
        }
        if consent.profile_id != profile.0 {
            return Err(ConsentRefusal::new(
                AuthorityError::ConsentMissing,
                ConsentCheck::OtherProfile,
            ));
        }

        // 3. The consented grant set must equal the plan's grant set.
        let consented: Vec<PlannedGrant> =
            serde_json::from_value(consent.grants).map_err(|_| {
                ConsentRefusal::new(AuthorityError::ConsentMissing, ConsentCheck::GrantsDiffer)
            })?;
        compare_grant_sets(&consented, &planned)?;

        // 4. Derive each target install from `(consent.profile_id, planned_grant.package_id)` inside this
        //    transaction, and verify every caller-supplied `install_id` matches it and belongs to
        //    `consent.profile_id`.
        let user = RoxUserIdStr::try_from(consent.granted_by).map_err(|_| {
            ConsentRefusal::new(AuthorityError::HostUnavailable, ConsentCheck::NoConsent)
        })?;
        let user_text: &str = user.as_ref();
        let mut targets = Vec::with_capacity(planned.len());
        for planned_grant in &planned {
            let row = sqlx::query!(
                r#"SELECT id, active_version FROM extension_installs
                   WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL"#,
                consent.profile_id,
                planned_grant.package_id.as_str()
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(ConsentRefusal::storage)?;
            let Some(row) = row else {
                return Err(ConsentRefusal::new(
                    AuthorityError::NotFound,
                    ConsentCheck::ForeignInstall,
                ));
            };
            let derived_install = InstallId(row.id);
            if !redemption.installs.is_empty() {
                let matched = redemption
                    .installs
                    .iter()
                    .find(|(package, _)| *package == planned_grant.package_id)
                    .is_some_and(|(_, install)| *install == derived_install);
                if !matched {
                    return Err(ConsentRefusal::new(
                        AuthorityError::NotFound,
                        ConsentCheck::ForeignInstall,
                    ));
                }
            }
            targets.push((derived_install, row.active_version));
        }
        // Reject any extra caller-supplied install that does not belong to `consent.profile_id`.
        for (package, install) in redemption.installs {
            let belongs = sqlx::query_scalar!(
                r#"SELECT EXISTS (
                       SELECT 1 FROM extension_installs
                       WHERE id = $1 AND profile_id = $2 AND package_id = $3 AND removed_at IS NULL
                   ) AS "belongs!""#,
                install.0,
                consent.profile_id,
                package.as_str()
            )
            .fetch_one(&mut *conn)
            .await
            .map_err(ConsentRefusal::storage)?;
            if !belongs {
                return Err(ConsentRefusal::new(
                    AuthorityError::NotFound,
                    ConsentCheck::ForeignInstall,
                ));
            }
        }

        // 5. Use the consent and write the plan's grants.
        sqlx::query!(
            r#"UPDATE extension_consents SET used_at = $2 WHERE id = $1"#,
            consent.id,
            at
        )
        .execute(&mut *conn)
        .await
        .map_err(ConsentRefusal::storage)?;

        let mut written = Vec::with_capacity(planned.len());
        for (planned_grant, (install, version)) in planned.iter().zip(targets) {
            let request = &planned_grant.grant;
            let id = GrantId::generate();
            let scope = serde_json::to_value(&request.scope)
                .map_err(|_| ConsentRefusal::storage_error(corrupt("scope")))?;
            let validity = serde_json::to_value(request.validity)
                .map_err(|_| ConsentRefusal::storage_error(corrupt("validity")))?;

            // An identical live grant already serves the call; keep it and write nothing.
            let inserted = sqlx::query!(
                r#"INSERT INTO extension_grants
                   (id, install_id, user_id, audience, capability, scope, validity, consent_id,
                    granted_for_version, created_at)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                   ON CONFLICT (install_id, user_id, capability, scope)
                       WHERE revoked_at IS NULL AND consumed_at IS NULL
                   DO NOTHING"#,
                id.0,
                install.0,
                user_text,
                audience_text(request.audience),
                request.capability.as_str(),
                scope,
                validity,
                consent.id,
                version,
                at
            )
            .execute(&mut *conn)
            .await
            .map_err(ConsentRefusal::storage)?;

            if inserted.rows_affected() == 1 {
                written.push(Grant {
                    id,
                    install,
                    user: user.clone(),
                    audience: request.audience,
                    capability: request.capability,
                    scope: request.scope.clone(),
                    validity: request.validity,
                    consent: ConsentId(consent.id),
                    consumed_at: None,
                    revoked_at: None,
                });
            }
        }
        Ok(written)
    }

    /// Journal a refused redemption on its own connection, so the row survives the caller's rollback.
    ///
    /// # Errors
    ///
    /// `host_unavailable` when the journal cannot be written.
    pub async fn journal_consent_denial(
        &self,
        actor: Option<&str>,
        operation: OperationId,
        profile: Option<ProfileId>,
        refusal: &ConsentRefusal,
        at: DateTime<Utc>,
    ) -> Result<(), AuthorityError> {
        sqlx::query!(
            r#"INSERT INTO extension_audit
               (id, occurred_at, operation_id, actor_id, profile_id, action, decision, result_code, detail)
               VALUES ($1, $2, $3, $4, $5, 'consent', 'deny', $6, jsonb_build_object('consent_check', $7::bigint))"#,
            uuid::Uuid::now_v7(),
            at,
            operation.0,
            actor,
            profile.map(|profile| profile.0),
            refusal.error.code(),
            refusal.check as i64
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(())
    }

    pub(super) async fn policy_in(
        conn: &mut PgConnection,
        user: &RoxUserIdStr<'_>,
        profile_team: Option<TeamId>,
        package: &PackageId,
    ) -> Result<Option<TeamPolicy>, AuthorityError> {
        let user_text: &str = user.as_ref();
        let rows = sqlx::query!(
            r#"SELECT effect AS "effect!", permission_ceiling FROM extension_team_policies
               WHERE package_id = $1
                 AND (team_id IN (SELECT team_id FROM team_user WHERE user_id = $2) OR team_id = $3)
               UNION ALL
               -- What the platform owner took away for everyone.
               SELECT 'deny', NULL FROM owner_global_defaults
               WHERE area = 'plugins' AND value -> 'unavailable' ? $1"#,
            package.as_str(),
            user_text,
            profile_team.map(|team| team.0)
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(unavailable)?;

        let mut policies = Vec::with_capacity(rows.len());
        for row in rows {
            let effect = match row.effect.as_str() {
                "allow" => PolicyEffect::Allow,
                "deny" => PolicyEffect::Deny,
                _ => return Err(corrupt("effect")),
            };
            let permission_ceiling = match row.permission_ceiling {
                None => None,
                Some(names) => Some(
                    names
                        .iter()
                        .map(|name| {
                            Capability::parse(name).ok_or_else(|| corrupt("permission_ceiling"))
                        })
                        .collect::<Result<_, _>>()?,
                ),
            };
            policies.push(TeamPolicy {
                effect,
                permission_ceiling,
            });
        }
        Ok(TeamPolicy::merge(policies))
    }
}

pub(super) fn unavailable(error: sqlx::Error) -> AuthorityError {
    tracing::warn!(?error, "extension authority storage failed");
    AuthorityError::HostUnavailable
}

/// A stored value this code did not write. Treated as an outage, never as a default.
pub(super) fn corrupt(what: &'static str) -> AuthorityError {
    tracing::error!(what, "extension authority row holds an unknown value");
    AuthorityError::HostUnavailable
}

/// Which redemption check failed. Stored as `extension_audit.detail.consent_check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentCheck {
    /// No unused, unexpired consent row for the operation.
    NoConsent = 1,
    /// The digest differs from the stored plan's, or the consent was given to another digest.
    StaleDigest = 2,
    /// The consent row lists grants the plan does not have.
    GrantSuperset = 3,
    /// The consent row misses grants the plan has.
    GrantSubset = 4,
    /// The consent row or the plan belongs to another profile.
    OtherProfile = 5,
    /// The consent row lists grants of another package.
    OtherPackage = 6,
    /// A planned package lands on no install of the plan's profile.
    ForeignInstall = 7,
    /// The stored plan is unreadable or no longer hashes to its digest.
    PlanUnreadable = 8,
    /// The grant sets differ in some other way.
    GrantsDiffer = 9,
    /// No stored plan with this operation id.
    NoPlan = 10,
    /// The caller's grant list differs from the stored plan's.
    CallerGrantsDiffer = 11,
}

/// A refused redemption: the closed code and the failed check.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("consent redemption refused: {error}")]
pub struct ConsentRefusal {
    /// The code apply answers.
    pub error: AuthorityError,
    /// The check that failed.
    pub check: ConsentCheck,
}

impl ConsentRefusal {
    fn new(error: AuthorityError, check: ConsentCheck) -> Self {
        Self { error, check }
    }

    fn storage(error: sqlx::Error) -> Self {
        Self::storage_error(unavailable(error))
    }

    fn storage_error(error: AuthorityError) -> Self {
        Self {
            error,
            check: ConsentCheck::NoConsent,
        }
    }

    /// Whether the refusal is a storage failure rather than a failed check.
    #[must_use]
    pub fn is_storage(&self) -> bool {
        self.error == AuthorityError::HostUnavailable
    }
}

/// One consent redemption.
#[derive(Debug, Clone, Copy)]
pub struct Redemption<'a> {
    /// The plan.
    pub operation: OperationId,
    /// Digest the apply carries.
    pub digest: &'a PlanDigest,
    /// Profile the apply targets; `None` takes the stored plan's profile.
    pub profile: Option<ProfileId>,
    /// The install each changed package lands on, new installs included.
    pub installs: &'a [(PackageId, InstallId)],
    /// A grant list the caller holds; it must equal the plan's. `None` when the caller holds none.
    pub expected: Option<&'a [PlannedGrant]>,
    /// Now.
    pub at: DateTime<Utc>,
}

/// Equal sets pass. Otherwise the most specific failed check.
fn compare_grant_sets(
    consented: &[PlannedGrant],
    planned: &[PlannedGrant],
) -> Result<(), ConsentRefusal> {
    let consented_set = canonical_grant_set(consented);
    let planned_set = canonical_grant_set(planned);
    if consented_set == planned_set {
        return Ok(());
    }
    let packages = |grants: &[PlannedGrant]| -> std::collections::BTreeSet<String> {
        grants
            .iter()
            .map(|grant| grant.package_id.as_str().to_owned())
            .collect()
    };
    let check = if packages(consented) != packages(planned) {
        ConsentCheck::OtherPackage
    } else if planned_set
        .iter()
        .all(|grant| consented_set.contains(grant))
    {
        ConsentCheck::GrantSuperset
    } else if consented_set
        .iter()
        .all(|grant| planned_set.contains(grant))
    {
        ConsentCheck::GrantSubset
    } else {
        ConsentCheck::GrantsDiffer
    };
    Err(ConsentRefusal::new(AuthorityError::ConsentMissing, check))
}

pub(super) fn audience_text(audience: Audience) -> &'static str {
    match audience {
        Audience::OnlyGranter => "self",
        Audience::Team => "team",
    }
}

#[async_trait]
impl AuthorityStore for PgAuthority {
    #[tracing::instrument(skip_all, fields(install = %install.0), err)]
    async fn snapshot(
        &self,
        install: InstallId,
        epoch: i64,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<GrantSnapshot>, AuthorityError> {
        // Grants and policy come from one snapshot: a read-only repeatable-read transaction.
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;

        let user_text: &str = user.as_ref();
        // Zero rows: the install is gone or its epoch moved. One row with a NULL grant id: no grant.
        let rows = sqlx::query!(
            r#"SELECT pr.team_id AS "profile_team?",
                      g.id AS "id?", g.user_id AS "user_id?", g.audience AS "audience?",
                      g.capability AS "capability?", g.scope AS "scope?", g.validity AS "validity?",
                      g.consent_id AS "consent_id?", g.consumed_at, g.revoked_at
               FROM extension_installs i
               JOIN extension_profiles pr ON pr.id = i.profile_id
               LEFT JOIN extension_grants g
                   ON g.install_id = i.id AND (g.user_id = $3 OR g.audience = 'team')
               WHERE i.id = $1 AND i.authority_epoch = $2"#,
            install.0,
            epoch,
            user_text
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?;

        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let profile_team = first.profile_team.map(TeamId);

        let mut grants = Vec::with_capacity(rows.len());
        for row in &rows {
            let Some(id) = row.id else {
                continue;
            };
            let (
                Some(user_id),
                Some(audience),
                Some(capability),
                Some(scope),
                Some(validity),
                Some(consent),
            ) = (
                row.user_id.clone(),
                row.audience.as_deref(),
                row.capability.as_deref(),
                row.scope.clone(),
                row.validity.clone(),
                row.consent_id,
            )
            else {
                return Err(corrupt("grant row"));
            };
            grants.push(Grant {
                id: GrantId(id),
                install,
                user: RoxUserIdStr::try_from(user_id).map_err(|_| corrupt("user_id"))?,
                audience: match audience {
                    "self" => Audience::OnlyGranter,
                    "team" => Audience::Team,
                    _ => return Err(corrupt("audience")),
                },
                capability: Capability::parse(capability).ok_or_else(|| corrupt("capability"))?,
                scope: serde_json::from_value::<Scope>(scope).map_err(|_| corrupt("scope"))?,
                validity: serde_json::from_value::<Validity>(validity)
                    .map_err(|_| corrupt("validity"))?,
                consent: ConsentId(consent),
                consumed_at: row.consumed_at,
                revoked_at: row.revoked_at,
            });
        }

        let policy = Self::policy_in(&mut tx, user, profile_team, package).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Some(GrantSnapshot { grants, policy }))
    }

    async fn policy(
        &self,
        user: &RoxUserIdStr<'_>,
        profile_team: Option<TeamId>,
        package: &PackageId,
    ) -> Result<Option<TeamPolicy>, AuthorityError> {
        let mut conn = self.pool.acquire().await.map_err(unavailable)?;
        Self::policy_in(&mut conn, user, profile_team, package).await
    }

    #[tracing::instrument(skip_all, fields(grant = %grant.0), err)]
    async fn consume_once(
        &self,
        grant: GrantId,
        operation: OperationId,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError> {
        let updated = sqlx::query!(
            r#"UPDATE extension_grants SET consumed_at = $3, consumed_by_operation = $2
               WHERE id = $1 AND consumed_at IS NULL AND revoked_at IS NULL
                 AND validity ->> 'kind' = 'once' AND (validity ->> 'operation')::uuid = $2"#,
            grant.0,
            operation.0,
            at
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(updated.rows_affected() == 1)
    }

    #[tracing::instrument(skip_all, fields(operation = %operation.0), err)]
    async fn record_consent(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        profile: ProfileId,
        package: &PackageId,
        grants: &[GrantRequest],
        granted_by: &RoxUserIdStr<'_>,
        at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<ConsentId, AuthorityError> {
        let granted_by_text: &str = granted_by.as_ref();
        let approved: Vec<PlannedGrant> = grants
            .iter()
            .map(|grant| PlannedGrant {
                package_id: package.clone(),
                grant: grant.clone(),
            })
            .collect();
        let approved = serde_json::to_value(&approved).map_err(|_| corrupt("grants"))?;
        // A repeat by the same person returns the first row's id. The no-op update makes RETURNING see it.
        let id = sqlx::query_scalar!(
            r#"INSERT INTO extension_consents
               (id, operation_id, plan_digest, profile_id, granted_by, granted_at, expires_at, grants)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
               ON CONFLICT (operation_id, plan_digest, granted_by)
               DO UPDATE SET operation_id = extension_consents.operation_id
               RETURNING id"#,
            ConsentId::generate().0,
            operation.0,
            digest.as_str(),
            profile.0,
            granted_by_text,
            at,
            expires_at,
            approved
        )
        .fetch_one(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(ConsentId(id))
    }

    #[tracing::instrument(skip_all, fields(operation = %operation.0, install = %install.0), err)]
    async fn consume_consent_and_grant(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        install: InstallId,
        grants: &[GrantRequest],
        at: DateTime<Utc>,
    ) -> Result<Vec<Grant>, AuthorityError> {
        let package = sqlx::query_scalar!(
            r#"SELECT package_id FROM extension_installs WHERE id = $1"#,
            install.0
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?
        .ok_or(AuthorityError::NotFound)?;
        let package = PackageId::parse(&package).map_err(|_| corrupt("package_id"))?;
        let expected: Vec<PlannedGrant> = grants
            .iter()
            .map(|grant| PlannedGrant {
                package_id: package.clone(),
                grant: grant.clone(),
            })
            .collect();
        let installs = [(package, install)];
        let redemption = Redemption {
            operation,
            digest: &digest,
            profile: None,
            installs: &installs,
            expected: Some(&expected),
            at,
        };

        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        match Self::consume_consent_and_grant_in(&mut tx, &redemption).await {
            Ok(written) => {
                tx.commit().await.map_err(unavailable)?;
                Ok(written)
            }
            Err(refusal) => {
                drop(tx);
                if !refusal.is_storage() {
                    self.journal_consent_denial(None, operation, None, &refusal, at)
                        .await?;
                }
                Err(refusal.error)
            }
        }
    }

    #[tracing::instrument(skip_all, fields(operation = %operation.0, install = %install.0), err)]
    async fn revoke(
        &self,
        operation: OperationId,
        install: InstallId,
        capabilities: &[Capability],
        by: &RoxUserIdStr<'_>,
        at: DateTime<Utc>,
    ) -> Result<RevokeCommit, AuthorityError> {
        let mut names: Vec<String> = capabilities
            .iter()
            .map(|capability| capability.as_str().to_owned())
            .collect();
        names.sort();
        names.dedup();
        let by_text: &str = by.as_ref();

        let mut tx = self.pool.begin().await.map_err(unavailable)?;

        // Same operation id: return the stored result, or refuse a different body.
        let stored = sqlx::query!(
            r#"SELECT install_id, capabilities, stopping_leases, authority_epoch, committed_at
               FROM extension_grant_revocations WHERE operation_id = $1"#,
            operation.0
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?;
        if let Some(stored) = stored {
            if stored.install_id != install.0 || stored.capabilities != names {
                return Err(AuthorityError::IdempotencyKeyReused);
            }
            return Ok(RevokeCommit {
                revoked: Vec::new(),
                authority_epoch: stored.authority_epoch,
                stopping: stored.stopping_leases.into_iter().map(LeaseId).collect(),
                committed_at: stored.committed_at,
                repeated: true,
            });
        }

        // The epoch moves first: the row lock orders this revocation against concurrent decisions' snapshots.
        let authority_epoch = sqlx::query_scalar!(
            r#"UPDATE extension_installs SET authority_epoch = authority_epoch + 1
               WHERE id = $1 RETURNING authority_epoch"#,
            install.0
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(unavailable)?
        .ok_or(AuthorityError::NotFound)?;

        let revoked = sqlx::query_scalar!(
            r#"UPDATE extension_grants SET revoked_at = $3, revoked_by = $4
               WHERE install_id = $1 AND capability = ANY($2) AND revoked_at IS NULL
               RETURNING id"#,
            install.0,
            &names,
            at,
            by_text
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?;

        // An intent never left the host: it is released. Every other live lease of a revoked capability stops.
        sqlx::query!(
            r#"UPDATE extension_leases SET state = 'released', stop_reason = 'revoked', updated_at = $3,
                   terminal_at = $3
               WHERE install_id = $1 AND capability = ANY($2) AND state = 'intent'"#,
            install.0,
            &names,
            at
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        let stopping = sqlx::query_scalar!(
            r#"UPDATE extension_leases SET state = 'stopping', stop_reason = 'revoked', updated_at = $3
               WHERE install_id = $1 AND capability = ANY($2)
                 AND state IN ('applying', 'unverified', 'active', 'unknown')
               RETURNING id"#,
            install.0,
            &names,
            at
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(unavailable)?;

        sqlx::query!(
            r#"INSERT INTO extension_grant_revocations
               (operation_id, install_id, capabilities, revoked_grants, stopping_leases, authority_epoch,
                revoked_by, committed_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#,
            operation.0,
            install.0,
            &names,
            &revoked,
            &stopping,
            authority_epoch,
            by_text,
            at
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;

        tx.commit().await.map_err(unavailable)?;
        Ok(RevokeCommit {
            revoked: revoked.into_iter().map(GrantId).collect(),
            authority_epoch,
            stopping: stopping.into_iter().map(LeaseId).collect(),
            committed_at: at,
            repeated: false,
        })
    }
}
