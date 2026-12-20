//! The lifecycle's broker and audit ports (`crate::domain::ports::{PermissionBroker, AuditSink}`) over
//! [`PgAuthority`], on the lifecycle's own transaction [`PgTx`]. Grants, consents and audit rows written here commit
//! or roll back with the profile change.
//!
//! Consent redemption takes the grants from the plan row bound by the digest ([`PgAuthority::redeem_consent_in`]),
//! never from the lifecycle's arguments. A refused redemption is journaled on a separate connection, so the deny
//! row survives the rollback of the apply transaction.

use std::collections::BTreeSet;

use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgConnection;

use super::store::{ConsentRefusal, PgAuthority, Redemption};
use crate::domain::authority::capability::{Capability, CapabilityStatus, Scope, Validity};
use crate::domain::authority::ids::TeamId as AuthorityTeamId;
use crate::domain::authority::model::{
    Audience, AuthorityError, GrantRequest, PermissionDiff, PolicyEffect,
};
use crate::domain::models::{
    Actor, AuditEntry, ChangeKind, ErrorCode, GrantSnapshot, InstallId, OperationId, PackageId,
    PortError, ProfileAccess, ProfileOwner,
};
use crate::domain::ports::{
    AuditSink, ChangeReview, ChangeVerdict, ConsentRedemption, ConsentState, PermissionBroker,
};
use crate::outbound::postgres::PgTx;

/// A storage failure as a lifecycle port error.
fn port(error: sqlx::Error) -> PortError {
    PortError::new(error)
}

/// An authority failure that is not a refusal, as a lifecycle port error.
fn authority_port(error: AuthorityError) -> PortError {
    PortError::new(error)
}

/// The caller's role in a team: `Some("member" | "admin" | "owner")`, or `None`.
async fn team_role(
    conn: &mut PgConnection,
    user_id: &str,
    team: uuid::Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT team_role::text AS "role!" FROM team_user WHERE user_id = $1 AND team_id = $2"#,
        user_id,
        team
    )
    .fetch_optional(&mut *conn)
    .await
}

/// What `user_id` may do with a profile of `owner`. Shared by the lifecycle port and the authority port
/// `ProfileAccess`, so both answer the same.
///
/// # Errors
///
/// A storage failure.
pub async fn profile_access_in(
    conn: &mut PgConnection,
    user_id: &str,
    owner: &ProfileOwner,
) -> Result<ProfileAccess, sqlx::Error> {
    Ok(match owner {
        ProfileOwner::Personal { user_id: owner_id } if owner_id.as_str() == user_id => {
            ProfileAccess::Manage
        }
        ProfileOwner::Personal { .. } => ProfileAccess::None,
        ProfileOwner::Team { team_id } => {
            match team_role(conn, user_id, team_id.0).await?.as_deref() {
                Some("admin" | "owner") => ProfileAccess::Manage,
                Some(_) => ProfileAccess::Read,
                None => ProfileAccess::None,
            }
        }
    })
}

/// A requested permission as a grant request, or the refusal code. Only enforced capabilities that may stand get
/// a grant from an install plan; `secrets.use` never does.
fn grant_request(
    capability: &str,
    scope: &serde_json::Value,
    audience: Audience,
) -> Result<GrantRequest, ErrorCode> {
    let capability = Capability::parse(capability).ok_or(ErrorCode::CapabilityUnknown)?;
    if !capability.allows_standing() || capability.status() != CapabilityStatus::Enforced {
        return Err(ErrorCode::CapabilityUnavailable);
    }
    let scope: Scope =
        serde_json::from_value(scope.clone()).map_err(|_| ErrorCode::InvalidInput)?;
    if !capability.allows_scope(&scope) {
        return Err(ErrorCode::InvalidInput);
    }
    Ok(GrantRequest {
        capability,
        scope,
        validity: Validity::Standing,
        audience,
    })
}

/// Live grants of an install, as `(capability, scope JSON)` texts, for the permission diff.
async fn live_grant_keys(
    conn: &mut PgConnection,
    install: InstallId,
) -> Result<BTreeSet<(String, String)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT capability, scope FROM extension_grants
           WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL"#,
        install.0
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            (
                row.capability,
                crate::domain::models::canonical_json_string(&row.scope),
            )
        })
        .collect())
}

impl PgAuthority {
    async fn review(
        conn: &mut PgConnection,
        review: ChangeReview<'_>,
    ) -> Result<ChangeVerdict, PortError> {
        let change = review.change;
        let audience = match review.profile.owner {
            ProfileOwner::Personal { .. } => Audience::OnlyGranter,
            ProfileOwner::Team { .. } => Audience::Team,
        };
        let release = review.to.or(review.from);
        let requested = release
            .map(|release| release.requested_permissions.as_slice())
            .unwrap_or_default();

        // The permissions this change asks for, before subtracting live grants.
        let mut asked = Vec::new();
        let mut denied = None;
        match change.kind {
            // Enable asks too: after a revocation the install has no live grants, and enabling it re-widens.
            ChangeKind::Install
            | ChangeKind::Update
            | ChangeKind::Rollback
            | ChangeKind::Enable => {
                for permission in requested {
                    match grant_request(&permission.capability, &permission.scope, audience) {
                        Ok(request) => asked.push(request),
                        Err(code) => denied = denied.or(Some(code)),
                    }
                }
            }
            ChangeKind::Grant => {
                let names = change.capabilities.as_deref().unwrap_or_default();
                if names.is_empty() {
                    denied = Some(ErrorCode::InvalidInput);
                }
                for name in names {
                    // A grant change names only capabilities the pinned release requests; their scope comes from it.
                    match requested
                        .iter()
                        .find(|permission| permission.capability == *name)
                    {
                        Some(permission) => {
                            match grant_request(&permission.capability, &permission.scope, audience)
                            {
                                Ok(request) => asked.push(request),
                                Err(code) => denied = denied.or(Some(code)),
                            }
                        }
                        None => denied = denied.or(Some(ErrorCode::CapabilityUnknown)),
                    }
                }
            }
            ChangeKind::Disable | ChangeKind::Remove | ChangeKind::Configure => {}
        }

        let live = match review.install {
            Some(install) => live_grant_keys(conn, install.id).await.map_err(port)?,
            None => BTreeSet::new(),
        };
        let mut added: Vec<GrantRequest> = Vec::new();
        for request in asked {
            let scope = serde_json::to_value(&request.scope).map_err(PortError::new)?;
            let key = (
                request.capability.as_str().to_owned(),
                crate::domain::models::canonical_json_string(&scope),
            );
            if !live.contains(&key) && !added.contains(&request) {
                added.push(request);
            }
        }

        // Team policy: a deny row refuses every change but disable and remove; a ceiling refuses capabilities
        // outside it.
        let team = match review.profile.owner {
            ProfileOwner::Team { team_id } => Some(AuthorityTeamId(team_id.0)),
            ProfileOwner::Personal { .. } => None,
        };
        if let Ok(user) = RoxUserIdStr::try_from(review.actor.user_id.as_str().to_owned()) {
            let policy = Self::policy_in(conn, &user, team, &change.package_id)
                .await
                .map_err(authority_port)?;
            if let Some(policy) = policy {
                let narrows = matches!(change.kind, ChangeKind::Disable | ChangeKind::Remove);
                if !narrows
                    && (policy.effect == PolicyEffect::Deny
                        || added
                            .iter()
                            .any(|request| !policy.admits(request.capability)))
                {
                    denied = Some(ErrorCode::PolicyDenied);
                }
            }
        } else {
            denied = Some(ErrorCode::Forbidden);
        }

        let consent_required = !added.is_empty();
        let permission_diff = serde_json::to_value(PermissionDiff {
            package_id: change.package_id.clone(),
            added,
        })
        .map_err(PortError::new)?;
        Ok(ChangeVerdict {
            denied,
            consent_required,
            permission_diff,
        })
    }
}

impl PermissionBroker<PgTx> for PgAuthority {
    async fn profile_access(
        &self,
        tx: &mut PgTx,
        actor: &Actor,
        owner: &ProfileOwner,
    ) -> Result<ProfileAccess, PortError> {
        profile_access_in(tx.connection(), actor.user_id.as_str(), owner)
            .await
            .map_err(port)
    }

    async fn review_change(
        &self,
        tx: &mut PgTx,
        review: ChangeReview<'_>,
    ) -> Result<ChangeVerdict, PortError> {
        Self::review(tx.connection(), review).await
    }

    async fn redeem_consent(
        &self,
        tx: &mut PgTx,
        redemption: ConsentRedemption<'_>,
    ) -> Result<ConsentState, PortError> {
        let installs: Vec<(PackageId, InstallId)> = redemption
            .targets
            .iter()
            .map(|(change, install, _)| (change.package_id.clone(), *install))
            .collect();
        let at = chrono::Utc::now();
        let checked = Redemption {
            operation: redemption.operation_id,
            digest: redemption.digest,
            profile: Some(redemption.profile_id),
            installs: &installs,
            expected: None,
            at,
        };
        match Self::consume_consent_and_grant_in(tx.connection(), &checked).await {
            Ok(_) => Ok(ConsentState::Redeemed),
            Err(refusal) if refusal.is_storage() => Err(authority_port(refusal.error)),
            Err(refusal) => {
                self.journal_consent_denial(
                    Some(redemption.actor.user_id.as_str()),
                    redemption.operation_id,
                    Some(redemption.profile_id),
                    &refusal,
                    at,
                )
                .await
                .map_err(authority_port)?;
                Ok(consent_state(&refusal))
            }
        }
    }

    async fn grant_snapshot(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
    ) -> Result<GrantSnapshot, PortError> {
        let rows = sqlx::query!(
            r#"SELECT id, user_id, audience, capability, scope, validity, consent_id, granted_for_version,
                      created_at
               FROM extension_grants
               WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL
               ORDER BY created_at, id"#,
            install_id.0
        )
        .fetch_all(tx.connection())
        .await
        .map_err(port)?;
        let grants: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|row| {
                serde_json::json!({
                    "id": row.id,
                    "userId": row.user_id,
                    "audience": row.audience,
                    "capability": row.capability,
                    "scope": row.scope,
                    "validity": row.validity,
                    "consentId": row.consent_id,
                    "grantedForVersion": row.granted_for_version,
                    "createdAt": row.created_at,
                })
            })
            .collect();
        Ok(GrantSnapshot(serde_json::Value::Array(grants)))
    }

    async fn restore_grants(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
        snapshot: &GrantSnapshot,
        operation_id: OperationId,
    ) -> Result<(), PortError> {
        let saved: Vec<SavedGrant> =
            serde_json::from_value(snapshot.0.clone()).map_err(PortError::new)?;
        let keep: Vec<uuid::Uuid> = saved.iter().map(|grant| grant.id).collect();
        let by = format!("operation:{}", operation_id.0);
        let now = chrono::Utc::now();
        let conn = tx.connection();

        let revoked = sqlx::query_scalar!(
            r#"UPDATE extension_grants SET revoked_at = $3, revoked_by = $4
               WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL AND NOT (id = ANY($2))
               RETURNING id"#,
            install_id.0,
            &keep,
            now,
            by
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(port)?;

        // A saved grant revoked since the snapshot is not revived: a new row with a new id is written.
        for grant in &saved {
            sqlx::query!(
                r#"INSERT INTO extension_grants
                   (id, install_id, user_id, audience, capability, scope, validity, consent_id,
                    granted_for_version, created_at)
                   SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10
                   WHERE NOT EXISTS (
                       SELECT 1 FROM extension_grants
                       WHERE id = $11 AND revoked_at IS NULL AND consumed_at IS NULL)
                   ON CONFLICT (install_id, user_id, capability, scope)
                       WHERE revoked_at IS NULL AND consumed_at IS NULL
                   DO NOTHING"#,
                uuid::Uuid::now_v7(),
                install_id.0,
                grant.user_id,
                grant.audience,
                grant.capability,
                grant.scope,
                grant.validity,
                grant.consent_id,
                grant.granted_for_version,
                now,
                grant.id
            )
            .execute(&mut *conn)
            .await
            .map_err(port)?;
        }

        if !revoked.is_empty() {
            sqlx::query!(
                r#"UPDATE extension_installs SET authority_epoch = authority_epoch + 1 WHERE id = $1"#,
                install_id.0
            )
            .execute(&mut *conn)
            .await
            .map_err(port)?;
        }
        Ok(())
    }

    async fn revoke_install(
        &self,
        tx: &mut PgTx,
        install_id: InstallId,
        operation_id: OperationId,
    ) -> Result<(), PortError> {
        let by = format!("operation:{}", operation_id.0);
        let now = chrono::Utc::now();
        let conn = tx.connection();
        // The epoch moves first: it orders this removal against concurrent decisions' snapshots.
        sqlx::query!(
            r#"UPDATE extension_installs SET authority_epoch = authority_epoch + 1 WHERE id = $1"#,
            install_id.0
        )
        .execute(&mut *conn)
        .await
        .map_err(port)?;
        sqlx::query!(
            r#"UPDATE extension_grants SET revoked_at = $2, revoked_by = $3
               WHERE install_id = $1 AND revoked_at IS NULL"#,
            install_id.0,
            now,
            by
        )
        .execute(&mut *conn)
        .await
        .map_err(port)?;
        sqlx::query!(
            r#"UPDATE extension_leases SET state = 'released', stop_reason = 'removed', updated_at = $2,
                   terminal_at = $2
               WHERE install_id = $1 AND state = 'intent'"#,
            install_id.0,
            now
        )
        .execute(&mut *conn)
        .await
        .map_err(port)?;
        sqlx::query!(
            r#"UPDATE extension_leases SET state = 'stopping', stop_reason = 'removed', updated_at = $2
               WHERE install_id = $1 AND state IN ('applying', 'unverified', 'active', 'unknown')"#,
            install_id.0,
            now
        )
        .execute(&mut *conn)
        .await
        .map_err(port)?;
        Ok(())
    }
}

/// One grant as [`PermissionBroker::grant_snapshot`] serializes it.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedGrant {
    id: uuid::Uuid,
    user_id: String,
    audience: String,
    capability: String,
    scope: serde_json::Value,
    validity: serde_json::Value,
    consent_id: uuid::Uuid,
    granted_for_version: String,
}

/// The lifecycle's view of a refused redemption. No consent row at all is `Missing`, so a program's apply turns
/// into `confirmation_required`; every other failed check refuses the apply.
fn consent_state(refusal: &ConsentRefusal) -> ConsentState {
    use super::store::ConsentCheck;
    match refusal.check {
        ConsentCheck::NoConsent => ConsentState::Missing { review_id: None },
        _ => ConsentState::Rejected {
            code: match refusal.error {
                AuthorityError::PlanStale => ErrorCode::PlanStale,
                AuthorityError::NotFound => ErrorCode::NotFound,
                _ => ErrorCode::ConsentMissing,
            },
        },
    }
}

impl AuditSink<PgTx> for PgAuthority {
    async fn record(&self, tx: &mut PgTx, entry: &AuditEntry) -> Result<(), PortError> {
        sqlx::query!(
            r#"INSERT INTO extension_audit
               (id, occurred_at, correlation_id, operation_id, actor_id, team_id, profile_id, install_id,
                package_id, version, action, decision, result_code)
               VALUES ($1, now(), $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)"#,
            uuid::Uuid::now_v7(),
            entry.correlation_id,
            entry.operation_id.map(|operation| operation.0),
            entry.actor_id.as_str(),
            entry.team_id.map(|team| team.0),
            entry.profile_id.map(|profile| profile.0),
            entry.install_id.map(|install| install.0),
            entry.package_id.as_ref().map(PackageId::as_str),
            entry.version.as_ref().map(|version| version.as_str()),
            entry.action.as_str(),
            entry.decision.map(|decision| decision.as_str()),
            entry.result_code
        )
        .execute(tx.connection())
        .await
        .map_err(port)?;
        Ok(())
    }
}
