//! The management router's ports (`inbound::http::ports`) over the platform. The router has already checked the
//! caller's right on the profile; every lookup here still matches the profile (contract 7, rule 3).

use std::sync::Arc;

use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::Platform;
use crate::domain::authority::capability::Capability;
use crate::domain::authority::ids::{
    InstallId as AuthorityInstallId, OperationId as AuthorityOp, TeamId as AuthorityTeamId,
};
use crate::domain::authority::model::{
    Actor as AuthorityActor, ActorKind as AuthorityActorKind, AuthorityError, PermissionDiff,
    PolicyEffect, TeamPolicy,
};
use crate::domain::authority::ports::{AuthorityStore, PlanReader};
use crate::domain::bot_template::TemplateBot;
use crate::domain::contribution_toggles::{self, ContributionDisableRecord};
use crate::domain::dependencies;
use crate::domain::models::{
    self, Actor, ActorKind, Admission, Application as DomainApplication, ChangeKind as DomainKind,
    ConsentNeed, ErrorCode as DomainCode, InstallId, InstallState, LifecycleError, OperationId,
    PackageId, PartId, PlanDigest, ProfileId, RestartScope as DomainRestart, UserId, Version,
};
use crate::domain::packs;
use crate::domain::safe_mode::{self, EnterSafeMode, ExitRefusal, SafeModeStore};
use crate::domain::slot_holders::{
    SlotChoice, SlotClaim, SlotHolderOverride, slot_candidates, slot_holders_with_overrides,
};
use crate::domain::theme::{self, DEFAULT_CONTRAST_PAIRS};
use crate::inbound::http::model::{
    AUDIT_PAGE_DEFAULT, AUDIT_PAGE_MAX, ActiveThemeView, Application, ApplyOutcome, ApplyRequest,
    AuditEntry, AuditPage, AuditQuery, BlastRadius, Blocker, BotTemplateCard, BotUpdateRequest,
    CatalogItem, CatalogPage, CatalogQuery, Change, ChangeKind, CompatibilityVerdict,
    ConsentReceipt, ConsentRequirement, ContributionToggleView, CrashReportView, EffectiveIdentity,
    EffectivePackage, EffectiveSet, HealthReportInput, HealthStatus, InstallHealth, LeaseCounts,
    PackPlanRequest, PackPlanStepView, PackPlanView, PackView, PackageDetail, PartView,
    PermissionDelta, PermissionRequirement, PermissionView, Plan, PlanEffect, PolicyVerdict,
    ProfileKind, ProfileView, RegistrationCounts, ReleaseSummary, RestartScope, RevokeOutcome,
    RevokeRequest, SafeModeEnter, SafeModeState, SetActiveThemeRequest, SetSlotHolderRequest,
    SlotHolderEntry, TestBundleView, UpdateAvailability,
};
use crate::inbound::http::ports::{
    Caller, ErrorCode, ExtensionAuthority, ExtensionLifecycle, PortError, ProfileOwner, TeamRole,
};
use sqlx::Row as _;

// ---------------------------------------------------------------------------- shared mapping

/// A lifecycle actor for a user, person or program, with a fresh correlation id.
pub(super) fn actor(user: &RoxUserIdStr<'static>, kind: ActorKind) -> Actor {
    Actor {
        user_id: UserId::new(user.as_ref()),
        kind,
        correlation_id: Uuid::now_v7(),
    }
}

/// An authority actor for a user.
pub(super) fn authority_actor(
    user: &RoxUserIdStr<'static>,
    kind: ActorKind,
    session: Option<Uuid>,
) -> AuthorityActor {
    AuthorityActor {
        user: user.clone(),
        kind: match kind {
            ActorKind::Person => AuthorityActorKind::PersonInSession,
            ActorKind::Program => AuthorityActorKind::Program,
        },
        session,
        operation: None,
    }
}

/// The closed code of an authority failure.
pub(super) fn authority_code(error: &AuthorityError) -> DomainCode {
    DomainCode::parse(error.code()).unwrap_or(DomainCode::HostUnavailable)
}

fn lifecycle_failure(error: LifecycleError) -> PortError {
    if let LifecycleError::Port(port) = &error {
        tracing::warn!(error = %port, "extension lifecycle port failed");
    }
    error.code().into()
}

fn authority_failure(error: AuthorityError) -> PortError {
    authority_code(&error).into()
}

fn storage(error: sqlx::Error) -> PortError {
    tracing::warn!(?error, "extension management read failed");
    ErrorCode::HostUnavailable.into()
}

fn safe_mode_failure(error: models::PortError) -> PortError {
    tracing::warn!(?error, "extension safe mode storage failed");
    ErrorCode::HostUnavailable.into()
}

fn invalid() -> PortError {
    ErrorCode::InvalidInput.into()
}

pub(super) fn package_id(raw: &str) -> Result<PackageId, DomainCode> {
    PackageId::parse(raw)
}

fn domain_kind(kind: ChangeKind) -> Result<DomainKind, PortError> {
    let name = serde_json::to_value(kind).map_err(|_| invalid())?;
    name.as_str()
        .and_then(DomainKind::parse)
        .ok_or_else(invalid)
}

fn wire_kind(kind: DomainKind) -> Result<ChangeKind, PortError> {
    serde_json::from_value(serde_json::Value::String(kind.as_str().to_owned()))
        .map_err(|_| ErrorCode::HostUnavailable.into())
}

pub(super) fn restart(scope: Option<DomainRestart>) -> RestartScope {
    match scope {
        None => RestartScope::None,
        Some(DomainRestart::ClientReload) => RestartScope::ClientReload,
        Some(DomainRestart::AgentSession) => RestartScope::AgentSession,
        Some(DomainRestart::Computer) => RestartScope::Computer,
    }
}

fn domain_change(change: Change) -> Result<models::Change, PortError> {
    Ok(models::Change {
        kind: domain_kind(change.kind)?,
        package_id: package_id(&change.package_id).map_err(PortError::from)?,
        version: change
            .version
            .map(|version| Version::parse(&version))
            .transpose()
            .map_err(PortError::from)?,
        parts: change
            .parts
            .map(|parts| parts.iter().map(|part| PartId::parse(part)).collect())
            .transpose()
            .map_err(PortError::from)?,
        capabilities: change.capabilities,
        settings: change.settings,
        ttl: change.ttl,
        bot: change.bot,
    })
}

fn wire_change(change: &models::Change) -> Result<Change, PortError> {
    Ok(Change {
        kind: wire_kind(change.kind)?,
        package_id: change.package_id.as_str().to_owned(),
        version: change.version.as_ref().map(|v| v.as_str().to_owned()),
        parts: change
            .parts
            .as_ref()
            .map(|parts| parts.iter().map(|part| part.as_str().to_owned()).collect()),
        capabilities: change.capabilities.clone(),
        settings: change.settings.clone(),
        ttl: change.ttl,
        bot: change.bot.clone(),
    })
}

/// Grants a plan adds, as `(package, capability, scope JSON text)`.
pub(super) fn plan_additions(plan: &models::Plan) -> Vec<(String, String, String)> {
    plan.effect
        .permission_diff
        .iter()
        .filter_map(|value| serde_json::from_value::<PermissionDiff>(value.clone()).ok())
        .flat_map(|diff| {
            diff.added.into_iter().map(move |grant| {
                (
                    diff.package_id.as_str().to_owned(),
                    grant.capability.as_str().to_owned(),
                    serde_json::to_string(&grant.scope).unwrap_or_default(),
                )
            })
        })
        .collect()
}

pub(super) fn consequences(plan: &models::Plan) -> Vec<String> {
    let mut codes: Vec<String> = plan
        .effect
        .steps
        .iter()
        .flat_map(|step| {
            step.consequences
                .iter()
                .map(|code| code.as_str().to_owned())
        })
        .collect();
    codes.sort();
    codes.dedup();
    codes
}

fn wire_plan(plan: &models::Plan, new_dependencies: Vec<String>) -> Result<Plan, PortError> {
    let profile_kind = match plan.effect.profile_kind {
        models::ProfileKind::Personal => ProfileKind::Personal,
        models::ProfileKind::Team => ProfileKind::Team,
    };
    Ok(Plan {
        plan_id: plan.plan_id.0,
        profile_id: plan.profile_id.0,
        digest: plan.digest.as_str().to_owned(),
        changes: plan
            .changes
            .iter()
            .map(wire_change)
            .collect::<Result<_, _>>()?,
        effect: PlanEffect {
            new_dependencies,
            dependents_affected: Vec::new(),
            permissions_added: plan_additions(plan)
                .into_iter()
                .map(|(package_id, capability, scope)| PermissionDelta {
                    package_id,
                    capability,
                    scope,
                })
                .collect(),
            permissions_removed: Vec::new(),
            widens: plan.consent == ConsentNeed::Required,
            blast_radius: BlastRadius {
                profile_kind,
                members_affected: 0,
                agents_affected: 0,
                computers_affected: 0,
            },
            restart: restart(plan.effect.steps.iter().find_map(|step| step.restart)),
            removal_consequences: consequences(plan),
            policy_decisions: plan
                .effect
                .blocked_by
                .iter()
                .filter(|blocked| blocked.code == DomainCode::PolicyDenied)
                .map(|blocked| blocked.code.as_str().to_owned())
                .collect(),
            blocked_by: plan
                .effect
                .blocked_by
                .iter()
                .map(|blocked| Blocker {
                    code: blocked.code.as_str().to_owned(),
                    package_id: blocked.package_id.as_str().to_owned(),
                })
                .collect(),
            bot: plan.effect.bot.clone(),
        },
        consent: match plan.consent {
            ConsentNeed::Required => ConsentRequirement::Required,
            ConsentNeed::NotRequired => ConsentRequirement::NotRequired,
        },
        expires_at: plan.expires_at,
    })
}

pub(super) fn application(application: DomainApplication) -> Application {
    match application {
        DomainApplication::Applied => Application::Applied,
        DomainApplication::RestartPending => Application::RestartPending,
        DomainApplication::ConfirmationRequired => Application::ConfirmationRequired,
        DomainApplication::Refused => Application::Refused,
        DomainApplication::Failed => Application::Failed,
        DomainApplication::Cancelled => Application::Cancelled,
        DomainApplication::Unknown => Application::Unknown,
    }
}

/// Live grant keys `(capability, scope JSON text)` of an install.
async fn live_grants(
    platform: &Platform,
    install: Uuid,
) -> Result<Vec<(String, String)>, PortError> {
    let rows = sqlx::query!(
        r#"SELECT capability, scope FROM extension_grants
           WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL"#,
        install
    )
    .fetch_all(platform.pool())
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .map(|row| (row.capability, models::canonical_json_string(&row.scope)))
        .collect())
}

/// Lease counts of an install: `active`, and `stopping` plus `cleanup_due`.
pub(super) async fn lease_counts(
    platform: &Platform,
    install: Uuid,
) -> Result<LeaseCounts, PortError> {
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE state = 'active') AS "active!",
                  count(*) FILTER (WHERE state IN ('stopping', 'cleanup_due')) AS "cleanup!"
           FROM extension_leases WHERE install_id = $1"#,
        install
    )
    .fetch_one(platform.pool())
    .await
    .map_err(storage)?;
    Ok(LeaseCounts {
        active: u32::try_from(row.active).unwrap_or(u32::MAX),
        cleanup_due: u32::try_from(row.cleanup).unwrap_or(u32::MAX),
    })
}

fn compatibility_verdict(admission: Admission) -> CompatibilityVerdict {
    match admission {
        Admission::Incompatible(code) => CompatibilityVerdict {
            ok: false,
            code: Some(code.as_str().to_owned()),
        },
        Admission::NotBundled => CompatibilityVerdict {
            ok: false,
            code: Some(DomainCode::ReleaseNotBundled.as_str().to_owned()),
        },
        Admission::Allowed | Admission::Revoked => CompatibilityVerdict {
            ok: true,
            code: None,
        },
    }
}

fn policy_verdict(
    policy: Option<&TeamPolicy>,
    facts: Option<&models::ReleaseFacts>,
    declared_permissions: &[String],
) -> PolicyVerdict {
    let Some(policy) = policy else {
        return PolicyVerdict {
            allowed: true,
            code: None,
        };
    };
    if policy.effect == PolicyEffect::Deny {
        return PolicyVerdict {
            allowed: false,
            code: Some(DomainCode::PolicyDenied.as_str().to_owned()),
        };
    }
    if let Some(facts) = facts {
        let blocked = facts.requested_permissions.iter().any(|permission| {
            Capability::parse(&permission.capability)
                .is_some_and(|capability| !policy.admits(capability))
        });
        if blocked {
            return PolicyVerdict {
                allowed: false,
                code: Some(DomainCode::PolicyDenied.as_str().to_owned()),
            };
        }
    }
    let declared_blocked = declared_permissions.iter().any(|permission| {
        Capability::parse(permission).is_some_and(|capability| !policy.admits(capability))
    });
    if declared_blocked {
        return PolicyVerdict {
            allowed: false,
            code: Some(DomainCode::PolicyDenied.as_str().to_owned()),
        };
    }
    PolicyVerdict {
        allowed: true,
        code: None,
    }
}

fn release_summary(facts: &models::ReleaseFacts) -> ReleaseSummary {
    let revoked = facts.admission == Admission::Revoked;
    ReleaseSummary {
        version: facts.version.as_str().to_owned(),
        published_at: facts.published_at,
        content_hash: facts.content_hash.clone(),
        revoked,
        revocation_reason: if revoked {
            facts.revocation_reason.clone()
        } else {
            None
        },
    }
}

fn catalog_item(
    platform: &Platform,
    facts: &models::ReleaseFacts,
    installed: Option<String>,
    policy: PolicyVerdict,
) -> CatalogItem {
    let id = facts.package_id.as_str();
    let current = platform
        .catalog()
        .current_of(&facts.package_id)
        .unwrap_or(facts);
    let revoked = current.admission == Admission::Revoked;
    CatalogItem {
        package_id: id.to_owned(),
        name_key: format!("{id}:name"),
        summary_key: format!("{id}:summary"),
        publisher: platform
            .catalog()
            .publisher_of(&facts.package_id)
            .to_owned(),
        latest_version: current.version.as_str().to_owned(),
        categories: platform.catalog().categories_of(&facts.package_id).to_vec(),
        installed_version: installed,
        compatibility: compatibility_verdict(current.admission),
        revoked,
        revocation_reason: if revoked {
            current.revocation_reason.clone()
        } else {
            None
        },
        policy,
        bot: platform
            .catalog()
            .bot_template_of(&facts.package_id, &current.version)
            .map(|template| BotTemplateCard {
                name: (&template.name).into(),
                description: (&template.description).into(),
                avatar: template.avatar.as_str().to_owned(),
            }),
        manifest: platform
            .catalog()
            .test_bundle_of(&facts.package_id, &current.version)
            .map(|bundle| bundle.manifest.clone()),
    }
}

async fn profile_team(
    platform: &Platform,
    profile: Option<Uuid>,
) -> Result<Option<AuthorityTeamId>, PortError> {
    let Some(profile) = profile else {
        return Ok(None);
    };
    let team_id = sqlx::query_scalar!(
        r#"SELECT team_id FROM extension_profiles WHERE id = $1 AND deleted_at IS NULL"#,
        profile
    )
    .fetch_optional(platform.pool())
    .await
    .map_err(storage)?
    .flatten();
    Ok(team_id.map(AuthorityTeamId))
}

fn update_availability(
    current: Option<&models::ReleaseFacts>,
    active_version: &str,
    live: &[(String, String)],
) -> Option<UpdateAvailability> {
    let current = current?;
    if current.version.as_str() == active_version {
        return None;
    }
    let compatible = current.admission == Admission::Allowed;
    let widens = current.requested_permissions.iter().any(|permission| {
        let scope = models::canonical_json_string(&permission.scope);
        !live
            .iter()
            .any(|(capability, held)| *capability == permission.capability && *held == scope)
    });
    Some(UpdateAvailability {
        version: current.version.as_str().to_owned(),
        compatible,
        widens,
    })
}

// ---------------------------------------------------------------------------- lifecycle port

/// `inbound::http::ports::ExtensionLifecycle` over the lifecycle service.
pub struct HttpLifecycle {
    platform: Arc<Platform>,
}

impl HttpLifecycle {
    /// Over `platform`.
    #[must_use]
    pub fn new(platform: Arc<Platform>) -> Self {
        Self { platform }
    }

    async fn installed(
        &self,
        caller: &Caller,
        profile: Option<Uuid>,
    ) -> Result<Vec<models::InstallView>, PortError> {
        let Some(profile) = profile else {
            return Ok(Vec::new());
        };
        let view = self
            .platform
            .lifecycle()
            .list(
                &actor(&caller.user_id, ActorKind::Person),
                Some(ProfileId(profile)),
            )
            .await
            .map_err(lifecycle_failure)?;
        Ok(view.installs)
    }
}

#[async_trait::async_trait]
impl ExtensionLifecycle for HttpLifecycle {
    async fn catalog(
        &self,
        caller: &Caller,
        query: CatalogQuery,
    ) -> Result<CatalogPage, PortError> {
        let installs = self.installed(caller, query.profile_id).await?;
        let team = profile_team(&self.platform, query.profile_id).await?;
        let text = query.query.as_deref().map(str::to_lowercase);
        let mut items = Vec::new();
        for release in self
            .platform
            .catalog()
            .releases()
            .iter()
            .filter(|release| release.current)
            .filter(|release| {
                text.as_deref().is_none_or(|text| {
                    self.platform
                        .catalog()
                        .matches_query(&release.facts.package_id, text)
                })
            })
            .filter(|release| {
                query.category.as_deref().is_none_or(|category| {
                    self.platform
                        .catalog()
                        .categories_of(&release.facts.package_id)
                        .iter()
                        .any(|item| item.eq_ignore_ascii_case(category))
                })
            })
        {
            let installed = installs
                .iter()
                .find(|view| view.install.package_id == release.facts.package_id)
                .map(|view| view.install.active_version.as_str().to_owned());
            let policy = self
                .platform
                .authority()
                .policy(&caller.user_id, team, &release.facts.package_id)
                .await
                .map_err(authority_failure)?;
            let declared = self
                .platform
                .catalog()
                .declared_permissions_of(&release.facts.package_id, &release.facts.version);
            items.push(catalog_item(
                &self.platform,
                &release.facts,
                installed,
                policy_verdict(policy.as_ref(), Some(&release.facts), declared),
            ));
        }
        let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
        Ok(CatalogPage {
            shown: total,
            total,
            items,
        })
    }

    async fn package(
        &self,
        caller: &Caller,
        package: &str,
        profile: Option<Uuid>,
    ) -> Result<PackageDetail, PortError> {
        let package_id = package_id(package).map_err(|_| ErrorCode::UnknownPackage)?;
        let facts = self
            .platform
            .catalog()
            .current_of(&package_id)
            .cloned()
            .ok_or(ErrorCode::UnknownPackage)?;
        let installs = self.installed(caller, profile).await?;
        let team = profile_team(&self.platform, profile).await?;
        let install = installs
            .iter()
            .find(|view| view.install.package_id == package_id)
            .map(|view| view.install.clone());
        let granted = match &install {
            Some(install) => live_grants(&self.platform, install.id.0).await?,
            None => Vec::new(),
        };
        let policy = self
            .platform
            .authority()
            .policy(&caller.user_id, team, &package_id)
            .await
            .map_err(authority_failure)?;
        let releases: Vec<ReleaseSummary> = self
            .platform
            .catalog()
            .releases_of(&package_id)
            .into_iter()
            .map(release_summary)
            .collect();
        let declared = self
            .platform
            .catalog()
            .declared_permissions_of(&package_id, &facts.version);
        let permissions: Vec<PermissionRequirement> = if !facts.requested_permissions.is_empty() {
            facts
                .requested_permissions
                .iter()
                .map(|permission| {
                    let scope = models::canonical_json_string(&permission.scope);
                    PermissionRequirement {
                        granted: granted.iter().any(|(capability, held)| {
                            *capability == permission.capability && *held == scope
                        }),
                        capability: permission.capability.clone(),
                        reason_key: format!("{package}:perm_{}", permission.capability),
                        scope,
                    }
                })
                .collect()
        } else {
            declared
                .iter()
                .map(|capability| PermissionRequirement {
                    granted: granted.iter().any(|(cap, _)| cap == capability),
                    capability: capability.clone(),
                    reason_key: format!("{package}:perm_{capability}"),
                    scope: String::new(),
                })
                .collect()
        };
        Ok(PackageDetail {
            item: catalog_item(
                &self.platform,
                &facts,
                install
                    .as_ref()
                    .map(|install| install.active_version.as_str().to_owned()),
                policy_verdict(policy.as_ref(), Some(&facts), declared),
            ),
            bundled_versions: self.platform.catalog().versions_of(&package_id),
            releases,
            parts: facts
                .parts
                .iter()
                .map(|part| PartView {
                    id: part.as_str().to_owned(),
                    name_key: format!("{package}:part_{}", part.as_str()),
                    enabled: install
                        .as_ref()
                        .is_some_and(|install| install.part_enabled(part)),
                })
                .collect(),
            permissions,
            dependencies: self
                .platform
                .catalog()
                .dependencies_of(&package_id, &facts.version)
                .to_vec(),
        })
    }

    async fn profiles(&self, caller: &Caller) -> Result<Vec<ProfileView>, PortError> {
        let me = actor(&caller.user_id, ActorKind::Person);
        self.platform
            .lifecycle()
            .ensure_default_profile(&me)
            .await
            .map_err(lifecycle_failure)?;
        let user: &str = caller.user_id.as_ref();
        let rows = sqlx::query!(
            r#"SELECT p.id, p.team_id, p.name, p.is_default, p.revision,
                      (SELECT count(*) FROM extension_installs i
                       WHERE i.profile_id = p.id AND i.removed_at IS NULL) AS "installs!",
                      (SELECT count(*) FROM extension_installs i
                       WHERE i.profile_id = p.id AND i.removed_at IS NULL AND i.enabled) AS "enabled_installs!",
                      COALESCE(
                          s.profile_id IS NOT NULL
                          OR (p.is_default AND p.user_id IS NOT NULL AND p.user_id = $1
                              AND NOT EXISTS (SELECT 1 FROM extension_profile_selections WHERE user_id = $1)),
                          false
                      ) AS "selected!",
                      tu.team_role::text AS "role?"
               FROM extension_profiles p
               LEFT JOIN extension_profile_selections s ON s.user_id = $1 AND s.profile_id = p.id
               LEFT JOIN team_user tu ON tu.user_id = $1 AND tu.team_id = p.team_id
               WHERE p.deleted_at IS NULL AND (p.user_id = $1 OR tu.user_id IS NOT NULL)
               ORDER BY p.team_id NULLS FIRST, p.created_at, p.id"#,
            user
        )
        .fetch_all(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|row| ProfileView {
                profile_id: row.id,
                kind: if row.team_id.is_some() {
                    ProfileKind::Team
                } else {
                    ProfileKind::Personal
                },
                team_id: row.team_id,
                name: row.name,
                is_default: row.is_default,
                selected: row.team_id.is_none() && row.selected,
                can_manage: row.team_id.is_none()
                    || matches!(row.role.as_deref(), Some("admin" | "owner")),
                revision: row.revision,
                installs: u32::try_from(row.installs).unwrap_or(u32::MAX),
                enabled_installs: u32::try_from(row.enabled_installs).unwrap_or(u32::MAX),
            })
            .collect())
    }

    async fn test_bundle(
        &self,
        caller: &Caller,
        package: &str,
        version: &str,
    ) -> Result<TestBundleView, PortError> {
        let unknown = || PortError::from(ErrorCode::UnknownPackage);
        let package_id = package_id(package).map_err(|_| unknown())?;
        let release = Version::parse(version).map_err(|_| unknown())?;
        let bundle = self
            .platform
            .catalog()
            .test_bundle_of(&package_id, &release)
            .ok_or_else(unknown)?;
        let set = self.effective(caller).await?;
        if !set
            .packages
            .iter()
            .any(|enabled| enabled.id == package && enabled.version == version)
        {
            return Err(unknown());
        }
        Ok(TestBundleView {
            package_id: package.to_owned(),
            version: version.to_owned(),
            manifest: bundle.manifest.clone(),
            worker_source: bundle.worker_source.clone(),
            worker_sha256: bundle.worker_sha256.clone(),
        })
    }

    async fn effective(&self, caller: &Caller) -> Result<EffectiveSet, PortError> {
        let me = actor(&caller.user_id, ActorKind::Person);
        let default_profile = self
            .platform
            .lifecycle()
            .ensure_default_profile(&me)
            .await
            .map_err(lifecycle_failure)?;
        let user: &str = caller.user_id.as_ref();
        let selected_personal = sqlx::query_scalar!(
            r#"SELECT COALESCE(
                   (SELECT s.profile_id FROM extension_profile_selections s
                    JOIN extension_profiles p ON p.id = s.profile_id
                    WHERE s.user_id = $1 AND p.deleted_at IS NULL),
                   $2
               ) AS "profile_id!""#,
            user,
            default_profile.id.0
        )
        .fetch_one(self.platform.pool())
        .await
        .map_err(storage)?;

        let primary_team = sqlx::query_scalar!(
            r#"SELECT p.team_id
               FROM extension_profiles p
               JOIN team_user tu ON tu.team_id = p.team_id
               WHERE tu.user_id = $1 AND p.deleted_at IS NULL
               ORDER BY p.created_at, p.id
               LIMIT 1"#,
            user
        )
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?
        .flatten();

        let identity = EffectiveIdentity {
            user_id: user.to_owned(),
            team_id: primary_team,
            profile_id: selected_personal,
        };
        // Safe mode: no package for this user, whatever the profile flags say.
        if let Some(record) = self
            .platform
            .store()
            .active(&UserId::new(user))
            .await
            .map_err(safe_mode_failure)?
        {
            return Ok(EffectiveSet {
                identity,
                packages: Vec::new(),
                slot_holders: std::collections::BTreeMap::new(),
                disabled_contributions: std::collections::BTreeMap::new(),
                safe_mode: Some(record.into()),
            });
        }

        // Enabled live installs across the user's teams and selected personal profile, team installs first.
        let rows = sqlx::query!(
            r#"SELECT i.id, i.profile_id, i.package_id, i.active_version, p.team_id,
                      t.expires_at AS "expires_at?", (t.actor_kind = 'program') AS "by_program?"
               FROM extension_installs i
               JOIN extension_profiles p ON p.id = i.profile_id
               LEFT JOIN extension_temporary_enables t
                 ON t.install_id = i.id AND t.closed_at IS NULL AND t.armed_generation = i.generation
               WHERE i.removed_at IS NULL AND i.state = 'installed' AND i.enabled AND p.deleted_at IS NULL
                 AND (t.expires_at IS NULL OR t.expires_at > now())
                 AND (p.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1)
                      OR p.id = $2)
               ORDER BY (p.team_id IS NOT NULL) DESC, i.created_at, i.id"#,
            user,
            selected_personal
        )
        .fetch_all(self.platform.pool())
        .await
        .map_err(storage)?;

        let mut seen = std::collections::BTreeSet::new();
        let mut packages = Vec::new();
        for row in rows {
            if !seen.insert(row.package_id.clone()) {
                continue;
            }
            let Ok(pkg_id) = PackageId::parse(&row.package_id) else {
                continue;
            };
            let policy = self
                .platform
                .authority()
                .policy(&caller.user_id, row.team_id.map(AuthorityTeamId), &pkg_id)
                .await
                .map_err(authority_failure)?;
            if policy
                .as_ref()
                .is_some_and(|policy| policy.effect == PolicyEffect::Deny)
            {
                continue;
            }
            let grant_caps = sqlx::query_scalar!(
                r#"SELECT DISTINCT capability FROM extension_grants
                   WHERE install_id = $1
                     AND (user_id = $2 OR audience = 'team')
                     AND revoked_at IS NULL AND consumed_at IS NULL
                     AND (validity ->> 'kind' <> 'until' OR (validity ->> 'at')::timestamptz > now())
                   ORDER BY capability"#,
                row.id,
                user
            )
            .fetch_all(self.platform.pool())
            .await
            .map_err(storage)?;
            let granted_capabilities: Vec<String> = grant_caps
                .into_iter()
                .filter(|cap| {
                    policy.as_ref().is_none_or(|policy| {
                        Capability::parse(cap).is_some_and(|capability| policy.admits(capability))
                    })
                })
                .collect();
            packages.push(EffectivePackage {
                id: row.package_id,
                version: row.active_version,
                install_id: row.id,
                profile_id: row.profile_id,
                granted_capabilities,
                expires_at: row.expires_at,
                enabled_by_agent: row.by_program.unwrap_or(false),
            });
        }
        packages.sort_by(|left, right| left.id.cmp(&right.id));
        let install_ids: Vec<Uuid> = packages.iter().map(|package| package.install_id).collect();
        let disabled_rows = if install_ids.is_empty() {
            Vec::new()
        } else {
            sqlx::query(
                r#"SELECT install_id, contribution_id, disabled, updated_by, updated_at
                   FROM extension_contribution_disables
                   WHERE install_id = ANY($1) AND disabled = TRUE"#,
            )
            .bind(&install_ids)
            .fetch_all(self.platform.pool())
            .await
            .map_err(storage)?
        };
        let disable_records: Vec<ContributionDisableRecord> = disabled_rows
            .into_iter()
            .filter_map(|row| {
                Some(ContributionDisableRecord {
                    install_id: InstallId(row.try_get("install_id").ok()?),
                    contribution_id: row.try_get("contribution_id").ok()?,
                    disabled: row.try_get("disabled").ok()?,
                    updated_by: row.try_get("updated_by").ok()?,
                    updated_at: row.try_get("updated_at").ok()?,
                })
            })
            .collect();
        let disabled_lookup = contribution_toggles::disabled_set(&disable_records);
        let mut disabled_contributions: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for package in &packages {
            let ids = contribution_toggles::disabled_ids_for_install(
                &disabled_lookup,
                InstallId(package.install_id),
            );
            if !ids.is_empty() {
                disabled_contributions.insert(package.id.clone(), ids);
            }
        }
        let overrides = load_slot_overrides(&self.platform, selected_personal).await?;
        let catalog = self.platform.catalog();
        let filtered_claims: Vec<(String, Vec<SlotClaim>)> = packages
            .iter()
            .filter_map(|package| {
                let id = PackageId::parse(&package.id).ok()?;
                let version = Version::parse(&package.version).ok()?;
                let raw_claims = catalog.slot_claims_of(&id, &version).to_vec();
                let active_claims = contribution_toggles::filter_enabled_contributions(
                    InstallId(package.install_id),
                    raw_claims,
                    &disabled_lookup,
                    |claim| claim.contribution_id.as_str(),
                );
                Some((package.id.clone(), active_claims))
            })
            .collect();
        let slot_holders = slot_holders_with_overrides(
            filtered_claims
                .iter()
                .map(|(pkg_id, claims)| (pkg_id.as_str(), claims.as_slice())),
            &overrides,
        );
        Ok(EffectiveSet {
            identity,
            packages,
            slot_holders,
            disabled_contributions,
            safe_mode: None,
        })
    }

    async fn safe_mode(&self, caller: &Caller) -> Result<SafeModeState, PortError> {
        let record = self
            .platform
            .store()
            .active(&UserId::new(caller.user_id.as_ref()))
            .await
            .map_err(safe_mode_failure)?;
        Ok(SafeModeState {
            safe_mode: record.map(Into::into),
        })
    }

    async fn enter_safe_mode(
        &self,
        caller: &Caller,
        request: SafeModeEnter,
    ) -> Result<SafeModeState, PortError> {
        let record = safe_mode::enter(
            self.platform.store(),
            &UserId::new(caller.user_id.as_ref()),
            ActorKind::Person,
            EnterSafeMode {
                reason: request.reason,
                device_id: request.device_id,
                suspects: request.suspects,
            },
            Utc::now(),
        )
        .await
        .map_err(safe_mode_failure)?;
        Ok(SafeModeState {
            safe_mode: Some(record.into()),
        })
    }

    async fn exit_safe_mode(&self, caller: &Caller) -> Result<SafeModeState, PortError> {
        match safe_mode::exit(
            self.platform.store(),
            &UserId::new(caller.user_id.as_ref()),
            ActorKind::Person,
        )
        .await
        {
            Ok(_) => Ok(SafeModeState { safe_mode: None }),
            Err(Ok(ExitRefusal::ConfirmationRequired)) => {
                Err(ErrorCode::ProgramCannotConsent.into())
            }
            Err(Err(error)) => Err(safe_mode_failure(error)),
        }
    }

    async fn template_bots(&self, caller: &Caller) -> Result<Vec<TemplateBot>, PortError> {
        self.platform
            .lifecycle()
            .template_bots(&actor(&caller.user_id, ActorKind::Person))
            .await
            .map_err(lifecycle_failure)
    }

    async fn update_template_bot(
        &self,
        caller: &Caller,
        bot: Uuid,
        request: BotUpdateRequest,
    ) -> Result<(), PortError> {
        let version = Version::parse(&request.version).map_err(PortError::from)?;
        self.platform
            .lifecycle()
            .update_template_bot(
                &actor(&caller.user_id, ActorKind::Person),
                bot,
                &version,
                &request.parts.into_iter().collect(),
            )
            .await
            .map_err(lifecycle_failure)
    }

    async fn profile_owner(&self, profile: Uuid) -> Result<Option<ProfileOwner>, PortError> {
        let row = sqlx::query!(
            r#"SELECT user_id, team_id FROM extension_profiles WHERE id = $1 AND deleted_at IS NULL"#,
            profile
        )
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(match row {
            None => None,
            Some(row) => match (row.user_id, row.team_id) {
                (Some(user), None) => Some(ProfileOwner::User(
                    RoxUserIdStr::try_from(user).map_err(|_| ErrorCode::HostUnavailable)?,
                )),
                (None, Some(team)) => Some(ProfileOwner::Team(team)),
                _ => return Err(ErrorCode::HostUnavailable.into()),
            },
        })
    }

    async fn plan(
        &self,
        caller: &Caller,
        profile: Uuid,
        changes: Vec<Change>,
    ) -> Result<Plan, PortError> {
        let changes = changes
            .into_iter()
            .map(domain_change)
            .collect::<Result<Vec<_>, _>>()?;
        let plan = self
            .platform
            .lifecycle()
            .plan(
                &actor(&caller.user_id, ActorKind::Person),
                Some(ProfileId(profile)),
                changes,
            )
            .await
            .map_err(lifecycle_failure)?;
        let installed: std::collections::BTreeSet<String> = self
            .installed(caller, Some(profile))
            .await?
            .into_iter()
            .map(|view| view.install.package_id.as_str().to_owned())
            .collect();
        let roots: Vec<String> = plan
            .changes
            .iter()
            .filter(|change| change.kind == DomainKind::Install)
            .map(|change| change.package_id.as_str().to_owned())
            .collect();
        let catalog = self.platform.catalog();
        let new_dependencies = dependencies::resolve_new_dependencies(&roots, &installed, |raw| {
            let Ok(pkg_id) = PackageId::parse(raw) else {
                return Vec::new();
            };
            let Some(current) = catalog.current_of(&pkg_id) else {
                return Vec::new();
            };
            catalog.dependencies_of(&pkg_id, &current.version).to_vec()
        });
        wire_plan(&plan, new_dependencies)
    }

    async fn consent(
        &self,
        caller: &Caller,
        profile: Uuid,
        plan: Uuid,
        digest: &str,
    ) -> Result<ConsentReceipt, PortError> {
        let operation = AuthorityOp(plan);
        let stored = PlanReader::plan(self.platform.store(), operation)
            .await
            .map_err(authority_failure)?
            .ok_or(ErrorCode::NotFound)?;
        if stored.profile.0 != profile {
            return Err(ErrorCode::NotFound.into());
        }
        let consent = self
            .platform
            .consent()
            .consent(
                &authority_actor(&caller.user_id, ActorKind::Person, None),
                operation,
                PlanDigest::from_hex(digest),
            )
            .await
            .map_err(authority_failure)?;
        Ok(ConsentReceipt {
            consent_id: consent.0,
            expires_at: stored.expires_at,
        })
    }

    async fn apply(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: &str,
        kind: ChangeKind,
        confirm: ApplyRequest,
    ) -> Result<ApplyOutcome, PortError> {
        let me = actor(&caller.user_id, ActorKind::Person);
        let operation_id = OperationId(confirm.plan_id);
        let operation = self
            .platform
            .lifecycle()
            .get_operation(&me, operation_id)
            .await
            .map_err(lifecycle_failure)?;
        if operation.profile_id.0 != profile {
            return Err(ErrorCode::NotFound.into());
        }
        let kind = domain_kind(kind)?;
        let single = matches!(
            operation.plan.changes.as_slice(),
            [change] if change.kind == kind && change.package_id.as_str() == package
        );
        if !single {
            return Err(invalid());
        }
        let outcome = self
            .platform
            .lifecycle()
            .apply(&me, operation_id, &PlanDigest::from_hex(confirm.digest))
            .await
            .map_err(lifecycle_failure)?;
        let active_version = match outcome.installs.first() {
            Some(install) => sqlx::query_scalar!(
                r#"SELECT active_version FROM extension_installs WHERE id = $1 AND removed_at IS NULL"#,
                install.0
            )
            .fetch_optional(self.platform.pool())
            .await
            .map_err(storage)?,
            None => None,
        };
        Ok(ApplyOutcome {
            plan_id: outcome.operation_id.0,
            application: application(outcome.application),
            changed: outcome.changed,
            code: outcome.code.map(|code| code.as_str().to_owned()),
            restored: outcome.restored,
            restart: restart(outcome.restart_scope),
            active_version,
            bot_id: outcome.bot_id,
        })
    }

    async fn diagnostics(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: Option<String>,
    ) -> Result<Vec<InstallHealth>, PortError> {
        let team = profile_team(&self.platform, Some(profile)).await?;
        let views = self.installed(caller, Some(profile)).await?;
        let enabled_packages: std::collections::BTreeSet<String> = views
            .iter()
            .filter(|view| view.install.enabled)
            .map(|view| view.install.package_id.as_str().to_owned())
            .collect();
        let mut records = Vec::new();
        for view in views {
            let install = view.install;
            if package
                .as_deref()
                .is_some_and(|package| install.package_id.as_str() != package)
            {
                continue;
            }
            let current = self.platform.catalog().current_of(&install.package_id);
            let live = live_grants(&self.platform, install.id.0).await?;
            let policy = self
                .platform
                .authority()
                .policy(&caller.user_id, team, &install.package_id)
                .await
                .map_err(authority_failure)?;
            let saved_state = install.state.as_str().to_owned();
            let deps = self
                .platform
                .catalog()
                .dependencies_of(&install.package_id, &install.active_version);
            let activation_state = dependencies::activation_state_for(
                &saved_state,
                install.enabled,
                deps,
                &enabled_packages,
            )
            .to_owned();
            let dependency_edges = dependencies::dependency_edges(deps, &enabled_packages);
            let report_row = sqlx::query(
                r#"SELECT contribution_id, error_message, occurred_at, activation_ms, chunk_bytes
                   FROM extension_health_reports
                   WHERE install_id = $1
                   ORDER BY occurred_at DESC
                   LIMIT 1"#,
            )
            .bind(install.id.0)
            .fetch_optional(self.platform.pool())
            .await
            .map_err(storage)?;
            let (activation_ms, chunk_bytes, last_crash_report) = match report_row {
                Some(row) => {
                    let activation_ms = row
                        .try_get::<Option<i32>, _>("activation_ms")
                        .ok()
                        .flatten()
                        .and_then(|v| u32::try_from(v).ok());
                    let chunk_bytes = row
                        .try_get::<Option<i64>, _>("chunk_bytes")
                        .ok()
                        .flatten()
                        .and_then(|v| u64::try_from(v).ok());
                    let contribution_id = row.try_get::<String, _>("contribution_id").ok();
                    let error_message = row
                        .try_get::<Option<String>, _>("error_message")
                        .ok()
                        .flatten();
                    let occurred_at = row.try_get::<DateTime<Utc>, _>("occurred_at").ok();
                    let crash = match (contribution_id, error_message, occurred_at) {
                        (Some(contribution_id), Some(error_message), Some(occurred_at))
                            if !error_message.is_empty() =>
                        {
                            Some(CrashReportView {
                                contribution_id,
                                error_message,
                                occurred_at,
                            })
                        }
                        _ => None,
                    };
                    (activation_ms, chunk_bytes, crash)
                }
                None => (None, None, None),
            };
            records.push(InstallHealth {
                install_id: install.id.0,
                package_id: install.package_id.as_str().to_owned(),
                state: saved_state.clone(),
                saved_state,
                activation_state,
                enabled: install.enabled,
                restart_pending: restart(install.restart_scope),
                active_version: Some(install.active_version.as_str().to_owned()),
                previous_version: install
                    .previous_version
                    .as_ref()
                    .map(|version| version.as_str().to_owned()),
                status: if install.state == InstallState::NeedsAttention {
                    HealthStatus::Failed
                } else if last_crash_report.is_some() {
                    HealthStatus::Degraded
                } else {
                    HealthStatus::Ok
                },
                last_operation: None,
                last_error: None,
                activation_ms,
                chunk_bytes,
                last_crash_report,
                dependency_edges,
                registrations: RegistrationCounts::default(),
                leases: lease_counts(&self.platform, install.id.0).await?,
                available_update: update_availability(
                    current,
                    install.active_version.as_str(),
                    &live,
                ),
                policy: policy_verdict(
                    policy.as_ref(),
                    current,
                    current.map_or(&[], |facts| {
                        self.platform
                            .catalog()
                            .declared_permissions_of(&facts.package_id, &facts.version)
                    }),
                ),
            });
        }
        Ok(records)
    }

    async fn slot_holders(
        &self,
        caller: &Caller,
        profile: Uuid,
    ) -> Result<Vec<SlotHolderEntry>, PortError> {
        let views = self.installed(caller, Some(profile)).await?;
        let overrides = load_slot_overrides(&self.platform, profile).await?;
        let catalog = self.platform.catalog();
        let enabled_claims: Vec<(String, Vec<SlotClaim>)> = views
            .into_iter()
            .filter(|view| view.install.enabled)
            .map(|view| {
                let claims = catalog
                    .slot_claims_of(&view.install.package_id, &view.install.active_version)
                    .to_vec();
                (view.install.package_id.as_str().to_owned(), claims)
            })
            .collect();
        let candidates = slot_candidates(
            enabled_claims
                .iter()
                .map(|(pkg_id, claims)| (pkg_id.as_str(), claims.as_slice())),
        );
        let resolved = slot_holders_with_overrides(
            enabled_claims
                .iter()
                .map(|(pkg_id, claims)| (pkg_id.as_str(), claims.as_slice())),
            &overrides,
        );
        let override_map: std::collections::BTreeMap<String, String> = overrides
            .iter()
            .map(|entry| (entry.holder_key(), entry.choice.as_str().to_owned()))
            .collect();
        let mut keys: std::collections::BTreeSet<String> = candidates.keys().cloned().collect();
        keys.extend(override_map.keys().cloned());
        Ok(keys
            .into_iter()
            .map(|holder_key| {
                let (slot_id, qualifier) = match holder_key.split_once(':') {
                    Some((slot, qual)) => (slot.to_owned(), qual.to_owned()),
                    None => (holder_key.clone(), String::new()),
                };
                SlotHolderEntry {
                    winner: resolved.get(&holder_key).cloned(),
                    candidates: candidates.get(&holder_key).cloned().unwrap_or_default(),
                    choice: override_map
                        .get(&holder_key)
                        .cloned()
                        .unwrap_or_else(|| SlotChoice::Auto.as_str().to_owned()),
                    holder_key,
                    slot_id,
                    qualifier,
                }
            })
            .collect())
    }

    async fn set_slot_holder(
        &self,
        caller: &Caller,
        profile: Uuid,
        request: SetSlotHolderRequest,
    ) -> Result<SlotHolderEntry, PortError> {
        let Some(choice) = SlotChoice::parse(&request.choice) else {
            return Err(invalid());
        };
        let user: &str = caller.user_id.as_ref();
        sqlx::query(
            r#"INSERT INTO extension_slot_holder_overrides (profile_id, slot_id, qualifier, choice, updated_by, updated_at)
               VALUES ($1, $2, $3, $4, $5, now())
               ON CONFLICT (profile_id, slot_id, qualifier) DO UPDATE SET
                   choice = EXCLUDED.choice,
                   updated_by = EXCLUDED.updated_by,
                   updated_at = now()"#,
        )
        .bind(profile)
        .bind(&request.slot_id)
        .bind(&request.qualifier)
        .bind(choice.as_str())
        .bind(user)
        .execute(self.platform.pool())
        .await
        .map_err(storage)?;

        let holder_key = if request.qualifier.is_empty() {
            request.slot_id.clone()
        } else {
            format!("{}:{}", request.slot_id, request.qualifier)
        };
        self.slot_holders(caller, profile)
            .await?
            .into_iter()
            .find(|entry| entry.holder_key == holder_key)
            .ok_or_else(|| ErrorCode::NotFound.into())
    }

    async fn record_health_report(
        &self,
        _caller: &Caller,
        profile: Uuid,
        report: HealthReportInput,
    ) -> Result<(), PortError> {
        let install_id: Uuid = sqlx::query_scalar::<_, Uuid>(
            r#"SELECT id FROM extension_installs
               WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL"#,
        )
        .bind(profile)
        .bind(&report.package_id)
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?
        .ok_or(ErrorCode::NotInstalled)?;
        let activation_ms = report
            .activation_ms
            .map(|v| i32::try_from(v).unwrap_or(i32::MAX));
        let chunk_bytes = report
            .chunk_bytes
            .map(|v| i64::try_from(v).unwrap_or(i64::MAX));
        sqlx::query(
            r#"INSERT INTO extension_health_reports (install_id, contribution_id, error_message, occurred_at, activation_ms, chunk_bytes)
               VALUES ($1, $2, $3, now(), $4, $5)
               ON CONFLICT (install_id, contribution_id) DO UPDATE SET
                   error_message = EXCLUDED.error_message,
                   occurred_at = now(),
                   activation_ms = EXCLUDED.activation_ms,
                   chunk_bytes = EXCLUDED.chunk_bytes"#,
        )
        .bind(install_id)
        .bind(&report.contribution_id)
        .bind(report.error_message.as_deref())
        .bind(activation_ms)
        .bind(chunk_bytes)
        .execute(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(())
    }

    async fn packs(&self, _caller: &Caller) -> Result<Vec<PackView>, PortError> {
        Ok(packs::builtin_packs()
            .into_iter()
            .map(|pack| PackView {
                id: pack.id,
                name: pack.name,
                description: pack.description,
                packages: pack
                    .packages
                    .into_iter()
                    .map(|pkg| pkg.as_str().to_owned())
                    .collect(),
            })
            .collect())
    }

    async fn plan_pack(
        &self,
        caller: &Caller,
        profile: Uuid,
        request: PackPlanRequest,
    ) -> Result<PackPlanView, PortError> {
        let pack = packs::builtin_packs()
            .into_iter()
            .find(|item| item.id == request.pack_id)
            .ok_or(ErrorCode::NotFound)?;
        let installed: std::collections::BTreeSet<PackageId> = self
            .installed(caller, Some(profile))
            .await?
            .into_iter()
            .map(|view| view.install.package_id)
            .collect();
        let available: std::collections::BTreeSet<PackageId> = self
            .platform
            .catalog()
            .releases()
            .iter()
            .filter(|release| release.current && release.facts.admission == Admission::Allowed)
            .map(|release| release.facts.package_id.clone())
            .collect();
        let plan = packs::build_pack_install_plan(&pack, &installed, &available);
        Ok(PackPlanView {
            pack_id: plan.pack_id,
            steps: plan
                .steps
                .into_iter()
                .map(|step| PackPlanStepView {
                    package_id: step.package_id.as_str().to_owned(),
                    kind: step.kind.as_str().to_owned(),
                })
                .collect(),
            rollback_steps: plan
                .rollback_steps
                .into_iter()
                .map(|step| PackPlanStepView {
                    package_id: step.package_id.as_str().to_owned(),
                    kind: step.kind.as_str().to_owned(),
                })
                .collect(),
            missing_packages: plan
                .missing_packages
                .into_iter()
                .map(|pkg| pkg.as_str().to_owned())
                .collect(),
            already_installed: plan
                .already_installed
                .into_iter()
                .map(|pkg| pkg.as_str().to_owned())
                .collect(),
        })
    }

    async fn active_theme(
        &self,
        _caller: &Caller,
        profile: Uuid,
    ) -> Result<Option<ActiveThemeView>, PortError> {
        let row = sqlx::query(
            r#"SELECT package_id, theme_id, tokens_json, updated_at
               FROM extension_active_theme WHERE profile_id = $1"#,
        )
        .bind(profile)
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let tokens_json: serde_json::Value = row.try_get("tokens_json").map_err(storage)?;
        let tokens: std::collections::BTreeMap<String, String> =
            serde_json::from_value(tokens_json).unwrap_or_default();
        Ok(Some(ActiveThemeView {
            package_id: row.try_get("package_id").map_err(storage)?,
            theme_id: row.try_get("theme_id").map_err(storage)?,
            tokens,
            updated_at: row.try_get("updated_at").map_err(storage)?,
        }))
    }

    async fn set_active_theme(
        &self,
        caller: &Caller,
        profile: Uuid,
        request: SetActiveThemeRequest,
    ) -> Result<Option<ActiveThemeView>, PortError> {
        let Some(pkg) = request.package_id else {
            sqlx::query("DELETE FROM extension_active_theme WHERE profile_id = $1")
                .bind(profile)
                .execute(self.platform.pool())
                .await
                .map_err(storage)?;
            return Ok(None);
        };
        let Some(theme_id) = request.theme_id else {
            return Err(invalid());
        };
        let validation = theme::validate_theme_contrast(&request.tokens, DEFAULT_CONTRAST_PAIRS);
        if !validation.valid {
            return Err(invalid());
        }
        let tokens_json = serde_json::to_value(&request.tokens).map_err(|_| invalid())?;
        let user: &str = caller.user_id.as_ref();
        sqlx::query(
            r#"INSERT INTO extension_active_theme (profile_id, package_id, theme_id, tokens_json, updated_by, updated_at)
               VALUES ($1, $2, $3, $4, $5, now())
               ON CONFLICT (profile_id) DO UPDATE SET
                   package_id = EXCLUDED.package_id,
                   theme_id = EXCLUDED.theme_id,
                   tokens_json = EXCLUDED.tokens_json,
                   updated_by = EXCLUDED.updated_by,
                   updated_at = now()"#,
        )
        .bind(profile)
        .bind(&pkg)
        .bind(&theme_id)
        .bind(tokens_json)
        .bind(user)
        .execute(self.platform.pool())
        .await
        .map_err(storage)?;
        self.active_theme(caller, profile).await
    }

    async fn contribution_toggles(
        &self,
        _caller: &Caller,
        profile: Uuid,
        package: &str,
    ) -> Result<Vec<ContributionToggleView>, PortError> {
        let install_id: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
            r#"SELECT id FROM extension_installs
               WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL"#,
        )
        .bind(profile)
        .bind(package)
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?;
        let Some(install_id) = install_id else {
            return Err(ErrorCode::NotInstalled.into());
        };
        let rows = sqlx::query(
            r#"SELECT contribution_id, disabled, updated_at
               FROM extension_contribution_disables
               WHERE install_id = $1
               ORDER BY contribution_id"#,
        )
        .bind(install_id)
        .fetch_all(self.platform.pool())
        .await
        .map_err(storage)?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(ContributionToggleView {
                contribution_id: row.try_get("contribution_id").map_err(storage)?,
                disabled: row.try_get("disabled").map_err(storage)?,
                updated_at: row.try_get("updated_at").map_err(storage)?,
            });
        }
        Ok(out)
    }

    async fn set_contribution_toggle(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: &str,
        contribution: &str,
        disabled: bool,
    ) -> Result<ContributionToggleView, PortError> {
        let install_id: Uuid = sqlx::query_scalar::<_, Uuid>(
            r#"SELECT id FROM extension_installs
               WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL"#,
        )
        .bind(profile)
        .bind(package)
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?
        .ok_or(ErrorCode::NotInstalled)?;
        let user: &str = caller.user_id.as_ref();
        sqlx::query(
            r#"INSERT INTO extension_contribution_disables (install_id, contribution_id, disabled, updated_by, updated_at)
               VALUES ($1, $2, $3, $4, now())
               ON CONFLICT (install_id, contribution_id) DO UPDATE SET
                   disabled = EXCLUDED.disabled,
                   updated_by = EXCLUDED.updated_by,
                   updated_at = now()"#,
        )
        .bind(install_id)
        .bind(contribution)
        .bind(disabled)
        .bind(user)
        .execute(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(ContributionToggleView {
            contribution_id: contribution.to_owned(),
            disabled,
            updated_at: Utc::now(),
        })
    }
}

async fn load_slot_overrides(
    platform: &Platform,
    profile_id: Uuid,
) -> Result<Vec<SlotHolderOverride>, PortError> {
    let rows = sqlx::query(
        r#"SELECT slot_id, qualifier, choice, updated_by, updated_at
           FROM extension_slot_holder_overrides
           WHERE profile_id = $1
           ORDER BY slot_id, qualifier"#,
    )
    .bind(profile_id)
    .fetch_all(platform.pool())
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let raw_choice: String = row.try_get("choice").ok()?;
            Some(SlotHolderOverride {
                slot_id: row.try_get("slot_id").ok()?,
                qualifier: row.try_get("qualifier").ok()?,
                choice: SlotChoice::parse(&raw_choice)?,
                updated_by: row.try_get("updated_by").ok()?,
                updated_at: row.try_get("updated_at").ok()?,
            })
        })
        .collect())
}

// ---------------------------------------------------------------------------- authority port

/// `inbound::http::ports::ExtensionAuthority` over the authority module.
pub struct HttpAuthority {
    platform: Arc<Platform>,
}

impl HttpAuthority {
    /// Over `platform`.
    #[must_use]
    pub fn new(platform: Arc<Platform>) -> Self {
        Self { platform }
    }
}

/// Revoke capabilities of the live install of `package` in `profile`, for HTTP and agent tools alike.
pub(super) async fn revoke_install(
    platform: &Platform,
    actor: &AuthorityActor,
    profile: Uuid,
    package: &str,
    operation: Uuid,
    capabilities: &[String],
) -> Result<crate::domain::authority::consent::RevokeOutcome, DomainCode> {
    let install = sqlx::query_scalar!(
        r#"SELECT id FROM extension_installs
           WHERE profile_id = $1 AND package_id = $2 AND removed_at IS NULL"#,
        profile,
        package
    )
    .fetch_optional(platform.pool())
    .await
    .map_err(|_| DomainCode::HostUnavailable)?
    .ok_or(DomainCode::NotInstalled)?;
    let capabilities = capabilities
        .iter()
        .map(|name| Capability::parse(name).ok_or(DomainCode::CapabilityUnknown))
        .collect::<Result<Vec<_>, _>>()?;
    platform
        .consent()
        .revoke(
            actor,
            AuthorityOp(operation),
            AuthorityInstallId(install),
            &capabilities,
        )
        .await
        .map_err(|error| authority_code(&error))
}

#[async_trait::async_trait]
impl ExtensionAuthority for HttpAuthority {
    async fn team_role(&self, caller: &Caller, team: Uuid) -> Result<Option<TeamRole>, PortError> {
        let user: &str = caller.user_id.as_ref();
        let role = sqlx::query_scalar!(
            r#"SELECT team_role::text AS "role!" FROM team_user WHERE user_id = $1 AND team_id = $2"#,
            user,
            team
        )
        .fetch_optional(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(match role.as_deref() {
            Some("owner") => Some(TeamRole::Owner),
            Some("admin") => Some(TeamRole::Admin),
            Some(_) => Some(TeamRole::Member),
            None => None,
        })
    }

    async fn permissions(&self, profile: Uuid) -> Result<Vec<PermissionView>, PortError> {
        let rows = sqlx::query!(
            r#"SELECT g.install_id, i.package_id, g.capability, g.scope, g.audience, g.granted_for_version,
                      g.created_at, g.validity
               FROM extension_grants g
               JOIN extension_installs i ON i.id = g.install_id
               WHERE i.profile_id = $1 AND i.removed_at IS NULL
                 AND g.revoked_at IS NULL AND g.consumed_at IS NULL
               ORDER BY i.package_id, g.capability, g.created_at"#,
            profile
        )
        .fetch_all(self.platform.pool())
        .await
        .map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|row| PermissionView {
                install_id: row.install_id,
                package_id: row.package_id,
                capability: row.capability,
                scope: row.scope.to_string(),
                audience: row.audience,
                granted_for_version: row.granted_for_version,
                granted_at: row.created_at,
                expires_at: row
                    .validity
                    .get("at")
                    .and_then(|at| serde_json::from_value::<DateTime<Utc>>(at.clone()).ok()),
            })
            .collect())
    }

    async fn revoke(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: &str,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, PortError> {
        let outcome = revoke_install(
            &self.platform,
            &authority_actor(&caller.user_id, ActorKind::Person, None),
            profile,
            package,
            request.operation_id,
            &request.capabilities,
        )
        .await?;
        Ok(RevokeOutcome {
            operation_id: request.operation_id,
            revoked: outcome
                .capabilities
                .iter()
                .map(|capability| capability.as_str().to_owned())
                .collect(),
            stopped_leases: u32::try_from(outcome.stopping_leases.len()).unwrap_or(u32::MAX),
            deactivated_parts: Vec::new(),
        })
    }

    async fn audit(&self, profile: Uuid, query: AuditQuery) -> Result<AuditPage, PortError> {
        let limit = query
            .limit
            .unwrap_or(AUDIT_PAGE_DEFAULT)
            .clamp(1, AUDIT_PAGE_MAX);
        let cursor = match query.cursor.as_deref() {
            None => None,
            Some(text) => {
                let (at, id) = text.split_once('|').ok_or_else(invalid)?;
                let at = DateTime::parse_from_rfc3339(at)
                    .map_err(|_| invalid())?
                    .with_timezone(&Utc);
                let id = Uuid::parse_str(id).map_err(|_| invalid())?;
                Some((at, id))
            }
        };
        let rows = sqlx::query!(
            r#"SELECT id, occurred_at, correlation_id, operation_id, actor_id, install_id, package_id, version,
                      action, decision, result_code
               FROM extension_audit
               WHERE profile_id = $1
                 AND ($2::text IS NULL OR package_id = $2)
                 AND ($3::timestamptz IS NULL OR (occurred_at, id) < ($3, $4))
               ORDER BY occurred_at DESC, id DESC
               LIMIT $5"#,
            profile,
            query.package_id,
            cursor.map(|(at, _)| at),
            cursor.map(|(_, id)| id).unwrap_or_default(),
            i64::from(limit) + 1
        )
        .fetch_all(self.platform.pool())
        .await
        .map_err(storage)?;
        let more = rows.len() > usize::try_from(limit).unwrap_or(usize::MAX);
        let entries: Vec<AuditEntry> = rows
            .into_iter()
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|row| AuditEntry {
                id: row.id,
                occurred_at: row.occurred_at,
                correlation_id: row.correlation_id,
                operation_id: row.operation_id,
                actor_id: row.actor_id,
                install_id: row.install_id,
                package_id: row.package_id,
                version: row.version,
                action: row.action,
                decision: row.decision.unwrap_or_default(),
                result_code: row.result_code,
            })
            .collect();
        let next_cursor = more
            .then(|| entries.last())
            .flatten()
            .map(|last| format!("{}|{}", last.occurred_at.to_rfc3339(), last.id));
        Ok(AuditPage {
            entries,
            next_cursor,
        })
    }
}
