//! Router tests over in-memory port doubles: success, negative and cleanup paths.
use super::*;
use crate::inbound::http::ports::{ProfileOwner, TeamRole};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use chrono::Utc;
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::models::{
    AuthorizedUserApiKey, CredentialOrigin, InternalIdentityClaims, RoxAuthorizationError,
    ValidatedCredential,
};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};
use tower::ServiceExt;

const KNOWN: &str = "rox.team-tasks";
const OWNER: &str = "macro|owner@example.test";
const STRANGER: &str = "macro|stranger@example.test";
const MEMBER: &str = "macro|member@example.test";
const ADMIN: &str = "macro|admin@example.test";

fn uid(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap().into_owned()
}
fn personal() -> Uuid {
    Uuid::from_u128(10)
}
fn team_profile() -> Uuid {
    Uuid::from_u128(20)
}
fn team() -> Uuid {
    Uuid::from_u128(30)
}

/// Tokens name the person: `owner`, `stranger`, `member`, `admin` are human sessions;
/// `api` and `agent` are programs.
#[derive(Clone)]
struct Authorization;
impl RoxAuthorizationService for Authorization {
    async fn authorize(&self, token: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        let user = match token {
            "stranger" => STRANGER,
            "member" => MEMBER,
            "admin" => ADMIN,
            _ => OWNER,
        };
        Ok(UserContext {
            user_id: user.into(),
            fusion_user_id: "fixture".into(),
            permissions: None,
            organization_id: None,
        })
    }
    async fn authorize_identity(
        &self,
        token: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        let mut credential = ValidatedCredential::session(self.authorize(token).await?);
        if token == "routine" {
            // A session signed for a routine: origin `Session`, no agent, a routine id.
            credential.identity.routine_id = Some(Uuid::now_v7());
        }
        credential.origin = match token {
            "owner" | "stranger" | "member" | "admin" | "routine" => CredentialOrigin::Session,
            "api" => CredentialOrigin::RoxApiJwt,
            "agent" => CredentialOrigin::Bot,
            _ => return Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
        };
        Ok(credential)
    }
    async fn authorize_user_api_key(
        &self,
        _: &str,
    ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
        Ok(AuthorizedUserApiKey {
            user_context: self.authorize("owner").await?,
            account_manager: None,
        })
    }
    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Ok(Some(self.authorize("owner").await?))
    }
}

struct StoredPlan {
    profile: Uuid,
    digest: String,
    changes: Vec<Change>,
    widens: bool,
}

/// In-memory lifecycle: plans, consents and installs keyed by profile.
#[derive(Default)]
struct FakeLifecycle {
    plans: Mutex<HashMap<Uuid, StoredPlan>>,
    consents: Mutex<HashSet<Uuid>>,
    installs: Mutex<HashMap<(Uuid, String), bool>>,
    grants: Arc<Mutex<Vec<(Uuid, PermissionView)>>>,
    safe: Mutex<Option<SafeModeView>>,
}
#[async_trait::async_trait]
impl ExtensionLifecycle for FakeLifecycle {
    async fn catalog(&self, _: &Caller, _: CatalogQuery) -> Result<CatalogPage, PortError> {
        Ok(CatalogPage {
            items: vec![item()],
            total: 1,
            shown: 1,
        })
    }
    async fn package(
        &self,
        _: &Caller,
        package: &str,
        _: Option<Uuid>,
    ) -> Result<PackageDetail, PortError> {
        if package != KNOWN {
            return Err(ErrorCode::UnknownPackage.into());
        }
        Ok(PackageDetail {
            item: item(),
            bundled_versions: vec!["1.1.0".into(), "1.0.0".into()],
            releases: vec![
                ReleaseSummary {
                    version: "1.1.0".into(),
                    published_at: None,
                    content_hash: "sha256:110".into(),
                    revoked: false,
                    revocation_reason: None,
                },
                ReleaseSummary {
                    version: "1.0.0".into(),
                    published_at: None,
                    content_hash: "sha256:100".into(),
                    revoked: false,
                    revocation_reason: None,
                },
            ],
            parts: vec![],
            permissions: vec![],
            dependencies: vec![],
        })
    }
    async fn profiles(&self, _: &Caller) -> Result<Vec<ProfileView>, PortError> {
        Ok(vec![])
    }
    async fn safe_mode(&self, _: &Caller) -> Result<SafeModeState, PortError> {
        Ok(SafeModeState {
            safe_mode: self.safe.lock().unwrap().clone(),
        })
    }
    async fn enter_safe_mode(
        &self,
        _: &Caller,
        request: SafeModeEnter,
    ) -> Result<SafeModeState, PortError> {
        let mut safe = self.safe.lock().unwrap();
        let view = safe.get_or_insert_with(|| SafeModeView {
            reason: request.reason,
            device_id: request.device_id,
            suspects: request.suspects,
            entered_at: chrono::DateTime::UNIX_EPOCH,
        });
        Ok(SafeModeState {
            safe_mode: Some(view.clone()),
        })
    }
    async fn exit_safe_mode(&self, _: &Caller) -> Result<SafeModeState, PortError> {
        *self.safe.lock().unwrap() = None;
        Ok(SafeModeState { safe_mode: None })
    }
    async fn test_bundle(
        &self,
        caller: &Caller,
        package: &str,
        version: &str,
    ) -> Result<TestBundleView, PortError> {
        let set = self.effective(caller).await?;
        if !set
            .packages
            .iter()
            .any(|enabled| enabled.id == package && enabled.version == version)
        {
            return Err(ErrorCode::UnknownPackage.into());
        }
        Ok(TestBundleView {
            package_id: package.to_owned(),
            version: version.to_owned(),
            manifest: serde_json::json!({"id": package}),
            worker_source: "self".to_owned(),
            worker_sha256: "00".repeat(32),
        })
    }
    async fn effective(&self, caller: &Caller) -> Result<EffectiveSet, PortError> {
        let safe = self.safe.lock().unwrap().clone();
        let packages = self
            .installs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, enabled)| **enabled && safe.is_none())
            .map(|((profile, package), _)| EffectivePackage {
                id: package.clone(),
                version: "1.1.0".into(),
                install_id: Uuid::from_u128(99),
                profile_id: *profile,
                granted_capabilities: vec![],
                expires_at: None,
                enabled_by_agent: false,
            })
            .collect();
        Ok(EffectiveSet {
            identity: EffectiveIdentity {
                user_id: caller.user_id.as_ref().to_owned(),
                team_id: None,
                profile_id: personal(),
            },
            packages,
            slot_holders: std::collections::BTreeMap::new(),
            disabled_contributions: std::collections::BTreeMap::new(),
            safe_mode: safe,
        })
    }
    async fn profile_owner(&self, profile: Uuid) -> Result<Option<ProfileOwner>, PortError> {
        Ok(if profile == personal() {
            Some(ProfileOwner::User(uid(OWNER)))
        } else if profile == team_profile() {
            Some(ProfileOwner::Team(team()))
        } else {
            None
        })
    }
    async fn plan(
        &self,
        _: &Caller,
        profile: Uuid,
        changes: Vec<Change>,
    ) -> Result<Plan, PortError> {
        if changes.iter().any(|change| change.package_id != KNOWN) {
            return Err(ErrorCode::UnknownPackage.into());
        }
        let widens = changes
            .iter()
            .any(|change| matches!(change.kind, ChangeKind::Install | ChangeKind::Grant));
        let plan_id = Uuid::now_v7();
        let digest = format!("sha256:{}", plan_id.simple());
        self.plans.lock().unwrap().insert(
            plan_id,
            StoredPlan {
                profile,
                digest: digest.clone(),
                changes: changes.clone(),
                widens,
            },
        );
        Ok(Plan {
            plan_id,
            profile_id: profile,
            digest,
            changes,
            effect: PlanEffect {
                new_dependencies: vec![],
                dependents_affected: vec![],
                permissions_added: vec![],
                permissions_removed: vec![],
                widens,
                blast_radius: BlastRadius {
                    profile_kind: ProfileKind::Personal,
                    members_affected: 1,
                    agents_affected: 0,
                    computers_affected: 0,
                },
                restart: RestartScope::None,
                removal_consequences: vec![],
                policy_decisions: vec![],
                blocked_by: vec![],
                bot: None,
            },
            consent: if widens {
                ConsentRequirement::Required
            } else {
                ConsentRequirement::NotRequired
            },
            expires_at: Utc::now() + chrono::Duration::minutes(10),
        })
    }
    async fn consent(
        &self,
        _: &Caller,
        profile: Uuid,
        plan: Uuid,
        digest: &str,
    ) -> Result<ConsentReceipt, PortError> {
        let plans = self.plans.lock().unwrap();
        let stored = plans
            .get(&plan)
            .filter(|stored| stored.profile == profile)
            .ok_or(PortError::from(ErrorCode::NotFound))?;
        if stored.digest != digest {
            return Err(ErrorCode::PlanStale.into());
        }
        self.consents.lock().unwrap().insert(plan);
        Ok(ConsentReceipt {
            consent_id: Uuid::now_v7(),
            expires_at: Utc::now() + chrono::Duration::minutes(10),
        })
    }
    async fn apply(
        &self,
        _: &Caller,
        profile: Uuid,
        package: &str,
        kind: ChangeKind,
        confirm: ApplyRequest,
    ) -> Result<ApplyOutcome, PortError> {
        let plans = self.plans.lock().unwrap();
        let stored = plans
            .get(&confirm.plan_id)
            .filter(|stored| stored.profile == profile)
            .ok_or(PortError::from(ErrorCode::NotFound))?;
        if stored.changes.len() != 1
            || stored.changes[0].kind != kind
            || stored.changes[0].package_id != package
        {
            return Err(ErrorCode::InvalidInput.into());
        }
        if stored.digest != confirm.digest {
            return Err(ErrorCode::PlanStale.into());
        }
        if stored.widens && !self.consents.lock().unwrap().contains(&confirm.plan_id) {
            return Err(ErrorCode::ConsentMissing.into());
        }
        let key = (profile, package.to_owned());
        let mut installs = self.installs.lock().unwrap();
        match kind {
            ChangeKind::Install => {
                installs.insert(key, true);
                self.grants.lock().unwrap().push((profile, grant(package)));
            }
            ChangeKind::Disable | ChangeKind::Enable => {
                let enabled = installs
                    .get_mut(&key)
                    .ok_or(PortError::from(ErrorCode::NotInstalled))?;
                *enabled = kind == ChangeKind::Enable;
            }
            ChangeKind::Remove => {
                installs
                    .remove(&key)
                    .ok_or(PortError::from(ErrorCode::NotInstalled))?;
                self.grants
                    .lock()
                    .unwrap()
                    .retain(|(owner, view)| !(*owner == profile && view.package_id == package));
            }
            _ => return Err(ErrorCode::NoPreviousVersion.into()),
        }
        Ok(ApplyOutcome {
            plan_id: confirm.plan_id,
            application: Application::Applied,
            changed: true,
            code: None,
            restored: None,
            restart: RestartScope::None,
            active_version: Some("1.1.0".into()),
            bot_id: None,
        })
    }
    async fn template_bots(&self, _: &Caller) -> Result<Vec<TemplateBot>, PortError> {
        Ok(Vec::new())
    }
    async fn update_template_bot(
        &self,
        _: &Caller,
        _: Uuid,
        _: BotUpdateRequest,
    ) -> Result<(), PortError> {
        Ok(())
    }
    async fn diagnostics(
        &self,
        _: &Caller,
        profile: Uuid,
        _: Option<String>,
    ) -> Result<Vec<InstallHealth>, PortError> {
        Ok(self
            .installs
            .lock()
            .unwrap()
            .iter()
            .filter(|((owner, _), _)| *owner == profile)
            .map(|((_, package), enabled)| InstallHealth {
                install_id: Uuid::from_u128(99),
                package_id: package.clone(),
                state: "installed".into(),
                saved_state: "installed".into(),
                activation_state: if *enabled {
                    "active".into()
                } else {
                    "disabled".into()
                },
                enabled: *enabled,
                restart_pending: RestartScope::None,
                active_version: Some("1.1.0".into()),
                previous_version: None,
                status: HealthStatus::Ok,
                last_operation: None,
                last_error: None,
                activation_ms: None,
                chunk_bytes: None,
                last_crash_report: None,
                dependency_edges: Vec::new(),
                registrations: RegistrationCounts::default(),
                leases: LeaseCounts::default(),
                available_update: None,
                policy: PolicyVerdict {
                    allowed: true,
                    code: None,
                },
            })
            .collect())
    }
}

/// In-memory authority sharing the grant list with the lifecycle double.
struct FakeAuthority {
    grants: Arc<Mutex<Vec<(Uuid, PermissionView)>>>,
}
#[async_trait::async_trait]
impl ExtensionAuthority for FakeAuthority {
    async fn team_role(
        &self,
        caller: &Caller,
        team_id: Uuid,
    ) -> Result<Option<TeamRole>, PortError> {
        if team_id != team() {
            return Ok(None);
        }
        Ok(if caller.user_id == uid(ADMIN) {
            Some(TeamRole::Admin)
        } else if caller.user_id == uid(MEMBER) {
            Some(TeamRole::Member)
        } else {
            None
        })
    }
    async fn permissions(&self, profile: Uuid) -> Result<Vec<PermissionView>, PortError> {
        Ok(self
            .grants
            .lock()
            .unwrap()
            .iter()
            .filter(|(owner, _)| *owner == profile)
            .map(|(_, view)| view.clone())
            .collect())
    }
    async fn revoke(
        &self,
        _: &Caller,
        profile: Uuid,
        package: &str,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, PortError> {
        let mut grants = self.grants.lock().unwrap();
        let before = grants.len();
        grants.retain(|(owner, view)| {
            !(*owner == profile
                && view.package_id == package
                && request.capabilities.contains(&view.capability))
        });
        if grants.len() == before {
            return Err(ErrorCode::NotInstalled.into());
        }
        Ok(RevokeOutcome {
            operation_id: request.operation_id,
            revoked: request.capabilities,
            stopped_leases: 0,
            deactivated_parts: vec![],
        })
    }
    async fn audit(&self, _: Uuid, _: AuditQuery) -> Result<AuditPage, PortError> {
        Ok(AuditPage {
            entries: vec![],
            next_cursor: None,
        })
    }
}

fn item() -> CatalogItem {
    CatalogItem {
        package_id: KNOWN.into(),
        name_key: "ext.rox.team-tasks.name".into(),
        summary_key: "ext.rox.team-tasks.summary".into(),
        publisher: "rox".into(),
        latest_version: "1.1.0".into(),
        categories: vec!["tasks".into()],
        installed_version: None,
        compatibility: CompatibilityVerdict {
            ok: true,
            code: None,
        },
        revoked: false,
        revocation_reason: None,
        policy: PolicyVerdict {
            allowed: true,
            code: None,
        },
        bot: None,
        manifest: None,
    }
}
fn grant(package: &str) -> PermissionView {
    PermissionView {
        install_id: Uuid::from_u128(99),
        package_id: package.into(),
        capability: "tasks.read".into(),
        scope: "team".into(),
        audience: "team".into(),
        granted_for_version: "1.1.0".into(),
        granted_at: Utc::now(),
        expires_at: None,
    }
}

struct Harness {
    app: Router,
    lifecycle: Arc<FakeLifecycle>,
}
fn harness() -> Harness {
    let lifecycle = Arc::new(FakeLifecycle::default());
    let authority = Arc::new(FakeAuthority {
        grants: lifecycle.grants.clone(),
    });
    let app = router(ExtensionRouterState {
        lifecycle: lifecycle.clone(),
        authority,
        authorization: RoxAuthorizationState::new(Arc::new(Authorization)),
    });
    Harness { app, lifecycle }
}

struct Reply {
    status: StatusCode,
    cache: String,
    body: serde_json::Value,
    raw: Vec<u8>,
}
async fn call(
    app: &Router,
    token: &str,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> Reply {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .header(CSRF_HEADER, "1");
    if token != "missing" {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let cache = response
        .headers()
        .get(CACHE_CONTROL)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let raw = to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body")
        .to_vec();
    let body = serde_json::from_slice(&raw).unwrap_or(serde_json::Value::Null);
    Reply {
        status,
        cache,
        body,
        raw,
    }
}
fn change(kind: &str) -> serde_json::Value {
    serde_json::json!({"changes":[{"kind":kind,"packageId":KNOWN}]})
}
async fn planned(app: &Router, token: &str, profile: Uuid, kind: &str) -> (Uuid, String) {
    let reply = call(
        app,
        token,
        "POST",
        &format!("/profiles/{profile}/plans"),
        change(kind),
    )
    .await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "plan {kind}: {:?}",
        reply.body
    );
    (
        reply.body["planId"].as_str().unwrap().parse().unwrap(),
        reply.body["digest"].as_str().unwrap().to_owned(),
    )
}
fn confirm(plan: Uuid, digest: &str) -> serde_json::Value {
    serde_json::json!({"planId":plan,"digest":digest})
}

#[tokio::test]
async fn owner_plans_consents_installs_and_reads_every_view() {
    let Harness { app, lifecycle } = harness();
    let profile = personal();
    let catalog = call(&app, "owner", "GET", "/catalog", serde_json::json!({})).await;
    assert_eq!(catalog.status, StatusCode::OK);
    assert_eq!(catalog.body["items"][0]["packageId"], KNOWN);
    let detail = call(
        &app,
        "owner",
        "GET",
        &format!("/catalog/{KNOWN}?profileId={profile}"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);

    let (plan, digest) = planned(&app, "owner", profile, "install").await;
    let consent = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/plans/{plan}/consent"),
        serde_json::json!({"digest":digest}),
    )
    .await;
    assert_eq!(consent.status, StatusCode::OK);
    let applied = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/install"),
        confirm(plan, &digest),
    )
    .await;
    assert_eq!(applied.status, StatusCode::OK);
    assert_eq!(applied.body["application"], "applied");
    assert!(
        lifecycle
            .installs
            .lock()
            .unwrap()
            .contains_key(&(profile, KNOWN.to_owned()))
    );

    for path in ["permissions", "diagnostics", "audit"] {
        let reply = call(
            &app,
            "owner",
            "GET",
            &format!("/profiles/{profile}/{path}"),
            serde_json::json!({}),
        )
        .await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        assert_eq!(reply.cache, "private, no-store", "{path}");
    }
    let grants = call(
        &app,
        "owner",
        "GET",
        &format!("/profiles/{profile}/permissions"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(grants.body.as_array().unwrap().len(), 1);
    assert_eq!(applied.cache, "private, no-store");
}

#[tokio::test]
async fn foreign_and_missing_profiles_answer_identically() {
    let Harness { app, lifecycle } = harness();
    let missing = Uuid::from_u128(404);
    let routes = |profile: Uuid| {
        vec![
            (
                "POST",
                format!("/profiles/{profile}/plans"),
                change("install"),
            ),
            (
                "GET",
                format!("/profiles/{profile}/permissions"),
                serde_json::json!({}),
            ),
            (
                "GET",
                format!("/profiles/{profile}/diagnostics"),
                serde_json::json!({}),
            ),
            (
                "GET",
                format!("/profiles/{profile}/audit"),
                serde_json::json!({}),
            ),
            (
                "GET",
                format!("/catalog/{KNOWN}?profileId={profile}"),
                serde_json::json!({}),
            ),
        ]
    };
    for ((method, foreign, body), (_, absent, _)) in
        routes(personal()).into_iter().zip(routes(missing))
    {
        let denied = call(&app, "stranger", method, &foreign, body.clone()).await;
        let gone = call(&app, "owner", method, &absent, body).await;
        assert_eq!(denied.status, StatusCode::NOT_FOUND, "{foreign}");
        assert_eq!(denied.status, gone.status, "{foreign}");
        assert_eq!(denied.raw, gone.raw, "{foreign}");
        assert_eq!(denied.body["code"], "not_found");
    }
    assert!(lifecycle.plans.lock().unwrap().is_empty());
}

#[tokio::test]
async fn team_profile_changes_need_admin_and_reads_need_membership() {
    let Harness { app, lifecycle } = harness();
    let profile = team_profile();
    let member_plan = call(
        &app,
        "member",
        "POST",
        &format!("/profiles/{profile}/plans"),
        change("install"),
    )
    .await;
    let outsider = call(
        &app,
        "stranger",
        "POST",
        &format!("/profiles/{profile}/plans"),
        change("install"),
    )
    .await;
    assert_eq!(member_plan.status, StatusCode::NOT_FOUND);
    assert_eq!(member_plan.raw, outsider.raw);
    assert!(lifecycle.plans.lock().unwrap().is_empty());
    let member_audit = call(
        &app,
        "member",
        "GET",
        &format!("/profiles/{profile}/audit"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(member_audit.status, StatusCode::NOT_FOUND);

    let member_read = call(
        &app,
        "member",
        "GET",
        &format!("/profiles/{profile}/permissions"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(member_read.status, StatusCode::OK);
    let outsider_read = call(
        &app,
        "stranger",
        "GET",
        &format!("/profiles/{profile}/permissions"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(outsider_read.status, StatusCode::NOT_FOUND);

    let (plan, digest) = planned(&app, "admin", profile, "install").await;
    let member_consent = call(
        &app,
        "member",
        "POST",
        &format!("/profiles/{profile}/plans/{plan}/consent"),
        serde_json::json!({"digest":digest}),
    )
    .await;
    assert_eq!(member_consent.status, StatusCode::NOT_FOUND);
    assert!(lifecycle.consents.lock().unwrap().is_empty());
}

#[tokio::test]
async fn unknown_package_is_reported_without_a_plan() {
    let Harness { app, lifecycle } = harness();
    let detail = call(
        &app,
        "owner",
        "GET",
        "/catalog/rox.nope",
        serde_json::json!({}),
    )
    .await;
    assert_eq!(detail.status, StatusCode::NOT_FOUND);
    assert_eq!(detail.body["code"], "unknown_package");
    let plan = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{}/plans", personal()),
        serde_json::json!({"changes":[{"kind":"install","packageId":"rox.nope"}]}),
    )
    .await;
    assert_eq!(plan.status, StatusCode::NOT_FOUND);
    assert_eq!(plan.body["code"], "unknown_package");
    assert!(lifecycle.plans.lock().unwrap().is_empty());
}

#[tokio::test]
async fn stale_digest_and_missing_consent_change_nothing() {
    let Harness { app, lifecycle } = harness();
    let profile = personal();
    let (plan, digest) = planned(&app, "owner", profile, "install").await;
    let install = format!("/profiles/{profile}/packages/{KNOWN}/install");

    let stale = call(
        &app,
        "owner",
        "POST",
        &install,
        confirm(plan, "sha256:other"),
    )
    .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.body["code"], "plan_stale");
    let stale_consent = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/plans/{plan}/consent"),
        serde_json::json!({"digest":"sha256:other"}),
    )
    .await;
    assert_eq!(stale_consent.body["code"], "plan_stale");

    let unconsented = call(&app, "owner", "POST", &install, confirm(plan, &digest)).await;
    assert_eq!(unconsented.status, StatusCode::CONFLICT);
    assert_eq!(unconsented.body["code"], "consent_missing");

    let wrong_route = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/enable"),
        confirm(plan, &digest),
    )
    .await;
    assert_eq!(wrong_route.status, StatusCode::BAD_REQUEST);
    assert_eq!(wrong_route.body["code"], "invalid_input");

    assert!(lifecycle.installs.lock().unwrap().is_empty());
    assert!(lifecycle.consents.lock().unwrap().is_empty());
    assert!(lifecycle.grants.lock().unwrap().is_empty());
}

#[tokio::test]
async fn programs_and_cross_site_posts_are_refused() {
    let Harness { app, lifecycle } = harness();
    let profile = personal();
    let (plan, digest) = planned(&app, "owner", profile, "install").await;
    let consent_path = format!("/profiles/{profile}/plans/{plan}/consent");
    for token in ["api", "agent", "routine"] {
        let consent = call(
            &app,
            token,
            "POST",
            &consent_path,
            serde_json::json!({"digest":digest}),
        )
        .await;
        assert_eq!(consent.status, StatusCode::FORBIDDEN, "{token}");
        let read = call(&app, token, "GET", "/profiles", serde_json::json!({})).await;
        assert_eq!(read.status, StatusCode::FORBIDDEN, "{token}");
        assert_eq!(read.cache, "private, no-store");
    }
    let unauthenticated = call(&app, "missing", "GET", "/profiles", serde_json::json!({})).await;
    assert_eq!(unauthenticated.status, StatusCode::UNAUTHORIZED);
    assert!(lifecycle.consents.lock().unwrap().is_empty());

    let request = Request::builder()
        .method("POST")
        .uri(&consent_path)
        .header("authorization", "Bearer owner")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::json!({"digest":digest}).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let cross = Request::builder()
        .method("POST")
        .uri(&consent_path)
        .header("authorization", "Bearer owner")
        .header(CSRF_HEADER, "1")
        .header("sec-fetch-site", "cross-site")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::json!({"digest":digest}).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(cross).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert!(lifecycle.consents.lock().unwrap().is_empty());
}

#[tokio::test]
async fn malformed_and_oversized_requests_get_the_fixed_body() {
    let Harness { app, lifecycle } = harness();
    let path = format!("/profiles/{}/plans", personal());
    let too_many: Vec<_> = (0..=MAX_PLAN_CHANGES)
        .map(|_| serde_json::json!({"kind":"install","packageId":KNOWN}))
        .collect();
    for body in [
        serde_json::json!({"changes":[]}),
        serde_json::json!({"changes":too_many}),
        serde_json::json!({"changes":[{"kind":"explode","packageId":KNOWN}]}),
        serde_json::json!({"changes":[{"kind":"install","packageId":KNOWN,"extra":1}]}),
    ] {
        let reply = call(&app, "owner", "POST", &path, body).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body, serde_json::json!({"code":"invalid_input"}));
        assert_eq!(reply.cache, "private, no-store");
    }
    let audit = call(
        &app,
        "owner",
        "GET",
        &format!("/profiles/{}/audit?limit=201", personal()),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(audit.status, StatusCode::BAD_REQUEST);
    assert!(lifecycle.plans.lock().unwrap().is_empty());
}

#[tokio::test]
async fn disable_revoke_and_remove_leave_no_grants_or_installs() {
    let Harness { app, lifecycle } = harness();
    let profile = personal();
    let (plan, digest) = planned(&app, "owner", profile, "install").await;
    call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/plans/{plan}/consent"),
        serde_json::json!({"digest":digest}),
    )
    .await;
    call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/install"),
        confirm(plan, &digest),
    )
    .await;

    let (plan, digest) = planned(&app, "owner", profile, "disable").await;
    let disabled = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/disable"),
        confirm(plan, &digest),
    )
    .await;
    assert_eq!(disabled.status, StatusCode::OK);
    assert!(!lifecycle.installs.lock().unwrap()[&(profile, KNOWN.to_owned())]);

    let revoke_path = format!("/profiles/{profile}/packages/{KNOWN}/permissions/revoke");
    let revoked = call(
        &app,
        "owner",
        "POST",
        &revoke_path,
        serde_json::json!({"operationId":Uuid::now_v7(),"capabilities":["tasks.read"]}),
    )
    .await;
    assert_eq!(revoked.status, StatusCode::OK);
    assert_eq!(revoked.body["revoked"], serde_json::json!(["tasks.read"]));
    assert!(lifecycle.grants.lock().unwrap().is_empty());
    let again = call(
        &app,
        "owner",
        "POST",
        &revoke_path,
        serde_json::json!({"operationId":Uuid::now_v7(),"capabilities":["tasks.read"]}),
    )
    .await;
    assert_eq!(again.body["code"], "not_installed");

    let (plan, digest) = planned(&app, "owner", profile, "remove").await;
    let removed = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/remove"),
        confirm(plan, &digest),
    )
    .await;
    assert_eq!(removed.status, StatusCode::OK);
    assert!(lifecycle.installs.lock().unwrap().is_empty());
    let health = call(
        &app,
        "owner",
        "GET",
        &format!("/profiles/{profile}/diagnostics"),
        serde_json::json!({}),
    )
    .await;
    assert_eq!(health.body, serde_json::json!([]));

    let (plan, digest) = planned(&app, "owner", profile, "remove").await;
    let twice = call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/remove"),
        confirm(plan, &digest),
    )
    .await;
    assert_eq!(twice.status, StatusCode::CONFLICT);
    assert_eq!(twice.body["code"], "not_installed");
}

#[test]
fn every_code_has_one_status_and_forbidden_is_concealed() {
    let (status, code) = ApiError::status_and_code(ErrorCode::Forbidden);
    assert_eq!((status, code), (StatusCode::NOT_FOUND, ErrorCode::NotFound));
    assert_eq!(
        ApiError::status_and_code(ErrorCode::ProgramCannotConsent).0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        ApiError::status_and_code(ErrorCode::ConsentMissing).0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        ApiError::status_and_code(ErrorCode::HostUnavailable).0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        ApiError::status_and_code(ErrorCode::Cancelled),
        (StatusCode::CONFLICT, ErrorCode::Cancelled)
    );
}

#[tokio::test]
async fn effective_endpoint_returns_enabled_packages_for_human_and_refuses_programs() {
    let Harness { app, lifecycle } = harness();
    let profile = personal();
    let (plan, digest) = planned(&app, "owner", profile, "install").await;
    call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/plans/{plan}/consent"),
        serde_json::json!({"digest": digest}),
    )
    .await;
    call(
        &app,
        "owner",
        "POST",
        &format!("/profiles/{profile}/packages/{KNOWN}/install"),
        confirm(plan, &digest),
    )
    .await;

    let response = call(&app, "owner", "GET", "/effective", serde_json::json!({})).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.cache, "private, no-store");
    assert_eq!(response.body["identity"]["profileId"], profile.to_string());
    assert_eq!(response.body["packages"][0]["id"], KNOWN);
    assert!(!lifecycle.installs.lock().unwrap().is_empty());

    let version = response.body["packages"][0]["version"].as_str().unwrap();
    let bundle_path = format!("/test-bundles/{KNOWN}/{version}");
    let bundle = call(&app, "owner", "GET", &bundle_path, serde_json::json!({})).await;
    assert_eq!(bundle.status, StatusCode::OK);
    assert_eq!(bundle.cache, "private, no-store");
    let other = format!("/test-bundles/{KNOWN}/99.0.0");
    let missing = call(&app, "owner", "GET", &other, serde_json::json!({})).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    for program in ["api", "agent", "routine"] {
        for path in ["/effective", bundle_path.as_str()] {
            let refused = call(&app, program, "GET", path, serde_json::json!({})).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{program} {path}");
            assert_eq!(refused.body["code"], "forbidden", "{program} {path}");
        }
    }

    // Safe mode empties the set and keeps the install; only a person leaves it.
    let agent_reason = call(
        &app,
        "owner",
        "POST",
        "/safe-mode",
        serde_json::json!({"reason": "agent"}),
    )
    .await;
    assert_eq!(agent_reason.status, StatusCode::BAD_REQUEST);
    let entered = call(
        &app,
        "owner",
        "POST",
        "/safe-mode",
        serde_json::json!({"reason": "crash_loop", "deviceId": "d-1", "suspects": [KNOWN]}),
    )
    .await;
    assert_eq!(entered.status, StatusCode::OK);
    assert_eq!(entered.body["safeMode"]["reason"], "crash_loop");
    let empty = call(&app, "owner", "GET", "/effective", serde_json::json!({})).await;
    assert_eq!(empty.body["packages"], serde_json::json!([]));
    assert_eq!(empty.body["safeMode"]["suspects"][0], KNOWN);
    assert!(!lifecycle.installs.lock().unwrap().is_empty());
    for program in ["api", "agent", "routine"] {
        let refused = call(
            &app,
            program,
            "POST",
            "/safe-mode/exit",
            serde_json::json!({}),
        )
        .await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{program}");
        assert_eq!(refused.body["code"], "program_cannot_consent", "{program}");
    }
    let left = call(
        &app,
        "owner",
        "POST",
        "/safe-mode/exit",
        serde_json::json!({}),
    )
    .await;
    assert_eq!(left.status, StatusCode::OK);
    let back = call(&app, "owner", "GET", "/effective", serde_json::json!({})).await;
    assert_eq!(back.body["packages"][0]["id"], KNOWN);
    assert!(back.body.get("safeMode").is_none());
}
