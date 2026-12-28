//! The agent tools' management port (`inbound::agent_tools::ports::ExtensionManagement`) over the platform. Every
//! caller here is a program: the lifecycle refuses it every consent and data deletion, and an apply that needs a
//! consent answers without changing anything.

use std::sync::Arc;

use uuid::Uuid;

use chrono::Utc;

use super::Platform;
use super::agent_context::profile_agent_context;
use super::dispatch::{HandlerCall, ToolDispatcher};
use super::http::{
    actor, authority_actor, consequences, lease_counts, package_id, plan_additions, revoke_install,
};
use crate::domain::authority::ids::{
    InstallId, PackageId as AuthorityPackageId, ProfileId as AuthorityProfileId,
};
use crate::domain::authority::model::{AuditAction, AuditEntry};
use crate::domain::authority::ports::AuthorityAudit;
use crate::domain::models::{
    self, ActorKind, Application as DomainApplication, ConsentNeed, ErrorCode, InstallState,
    LifecycleError, OperationId, PartId, PlanDigest, ProfileId, UserId, Version,
};
use crate::domain::safe_mode::{self, EnterSafeMode, ExitRefusal, SafeModeReason, SafeModeStore};
use crate::domain::slot_holders::slot_holders;
use crate::inbound::agent_tools::ports::{
    ApplyOutcome, ApplyRequest, Caller, CallerKind, Change, ChangeKind, ConsentNeed as WireConsent,
    DeleteDataOutcome, DeleteDataRequest, DeletedClass, ExtensionManagement, HealthQuery,
    HealthRecord, HealthReport, InstallFilter, InstallView, ListQuery, ManagementError,
    PackageAgentContext, PackageDetails, PackageToolCall, PackageToolRegistration,
    PackageToolResult, PartView, PermissionView, Plan, PlanEffect, PlanRequest, ProfileInstalls,
    ReadQuery, ReadSection, RegistrationCounts, RevokeOutcome, RevokeRequest, SafeModeOutcome,
    SearchItem, SearchQuery, SearchResult, SettingValue, StoppedLease, SurfacesQuery,
    SurfacesReport,
};

fn kind_of(caller: &Caller) -> ActorKind {
    match caller.kind {
        CallerKind::Person => ActorKind::Person,
        CallerKind::Program => ActorKind::Program,
    }
}

/// The next step a model reads for each code it can get here.
fn next_step(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::ProgramCannotConsent | ErrorCode::ConsentMissing => {
            "Ask the user to confirm this change on the Extensions page; an agent cannot consent."
        }
        ErrorCode::NotFound | ErrorCode::UnknownPackage => {
            "Check the package id and the profile with extensions_list."
        }
        ErrorCode::Forbidden | ErrorCode::PolicyDenied => {
            "Tell the user this change needs a profile manager or is refused by team policy."
        }
        ErrorCode::PlanStale | ErrorCode::PlanExpired => "Make a new plan and apply that one.",
        ErrorCode::InvalidInput => "Fix the arguments and call again.",
        _ => "Tell the user the extension service could not complete the request.",
    }
}

fn refuse(code: ErrorCode) -> ManagementError {
    ManagementError::new(code, next_step(code))
}

fn failure(error: LifecycleError) -> ManagementError {
    if let LifecycleError::Port(port) = &error {
        tracing::warn!(error = %port, "extension lifecycle port failed");
    }
    refuse(error.code())
}

fn domain_change(change: Change) -> Result<models::Change, ManagementError> {
    let invalid = || refuse(ErrorCode::InvalidInput);
    let kind = serde_json::to_value(change.kind).map_err(|_| invalid())?;
    let kind = kind
        .as_str()
        .and_then(models::ChangeKind::parse)
        .ok_or_else(invalid)?;
    let settings = change.settings.map(|settings| {
        serde_json::Value::Object(
            settings
                .into_iter()
                .map(|(key, value)| {
                    let value = match value {
                        SettingValue::Bool(flag) => serde_json::Value::Bool(flag),
                        SettingValue::Number(number) => serde_json::Number::from_f64(number)
                            .map_or(serde_json::Value::Null, serde_json::Value::Number),
                        SettingValue::Text(text) => serde_json::Value::String(text),
                    };
                    (key, value)
                })
                .collect(),
        )
    });
    Ok(models::Change {
        kind,
        package_id: package_id(&change.package_id).map_err(refuse)?,
        version: change
            .version
            .map(|version| Version::parse(&version))
            .transpose()
            .map_err(refuse)?,
        parts: change
            .parts
            .map(|parts| parts.iter().map(|part| PartId::parse(part)).collect())
            .transpose()
            .map_err(refuse)?,
        capabilities: change.capabilities,
        settings,
        ttl: change.ttl,
        // An agent knows no interface language: its plan shows the English names.
        bot: None,
    })
}

fn wire_change(change: &models::Change) -> Change {
    Change {
        kind: serde_json::from_value(serde_json::Value::String(change.kind.as_str().to_owned()))
            .unwrap_or(ChangeKind::Install),
        package_id: change.package_id.as_str().to_owned(),
        version: change.version.as_ref().map(|v| v.as_str().to_owned()),
        parts: change
            .parts
            .as_ref()
            .map(|parts| parts.iter().map(|part| part.as_str().to_owned()).collect()),
        capabilities: change.capabilities.clone(),
        settings: None,
        ttl: change.ttl,
    }
}

fn part_views(install: &models::Install, facts: Option<&models::ReleaseFacts>) -> Vec<PartView> {
    facts
        .map(|facts| {
            facts
                .parts
                .iter()
                .map(|part| PartView {
                    part_id: part.as_str().to_owned(),
                    kinds: Vec::new(),
                    enabled: install.part_enabled(part),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `inbound::agent_tools::ports::ExtensionManagement` over the platform.
pub struct AgentManagement {
    platform: Arc<Platform>,
    tools: Arc<ToolDispatcher>,
}

impl AgentManagement {
    /// Over `platform`, with no package tool.
    #[must_use]
    pub fn new(platform: Arc<Platform>) -> Self {
        Self {
            platform,
            tools: Arc::new(ToolDispatcher::default()),
        }
    }

    /// Package tools come from `tools`.
    #[must_use]
    pub fn with_tools(mut self, tools: Arc<ToolDispatcher>) -> Self {
        self.tools = tools;
        self
    }

    async fn profile_view(
        &self,
        caller: &Caller,
        profile: Option<Uuid>,
    ) -> Result<models::ProfileView, ManagementError> {
        self.platform
            .lifecycle()
            .list(
                &actor(&caller.user_id, kind_of(caller)),
                profile.map(ProfileId),
            )
            .await
            .map_err(failure)
    }
}

#[async_trait::async_trait]
impl ExtensionManagement for AgentManagement {
    async fn search(
        &self,
        caller: &Caller,
        query: SearchQuery,
    ) -> Result<SearchResult, ManagementError> {
        let view = self.profile_view(caller, None).await?;
        let text = query.query.as_deref().map(str::to_lowercase);
        let items: Vec<SearchItem> = self
            .platform
            .catalog()
            .releases()
            .iter()
            .filter(|release| release.current)
            .filter(|release| {
                query.category.as_deref().is_none_or(|category| {
                    self.platform
                        .catalog()
                        .categories_of(&release.facts.package_id)
                        .iter()
                        .any(|item| item.eq_ignore_ascii_case(category))
                })
            })
            .filter(|release| {
                text.as_deref().is_none_or(|text| {
                    self.platform
                        .catalog()
                        .matches_query(&release.facts.package_id, text)
                })
            })
            .filter_map(|release| {
                let install = view
                    .installs
                    .iter()
                    .find(|installed| installed.install.package_id == release.facts.package_id);
                if query
                    .installed
                    .is_some_and(|wanted| wanted != install.is_some())
                {
                    return None;
                }
                let id = release.facts.package_id.as_str();
                Some(SearchItem {
                    package_id: id.to_owned(),
                    title: id.to_owned(),
                    summary: String::new(),
                    version: release.facts.version.as_str().to_owned(),
                    publisher: id.split('.').next().unwrap_or_default().to_owned(),
                    installed: install.is_some(),
                    enabled: install.is_some_and(|installed| installed.install.enabled),
                })
            })
            .collect();
        let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
        Ok(SearchResult {
            items,
            total,
            shown: total,
            untrusted: true,
        })
    }

    async fn read(
        &self,
        caller: &Caller,
        query: ReadQuery,
    ) -> Result<PackageDetails, ManagementError> {
        let package =
            package_id(&query.package_id).map_err(|_| refuse(ErrorCode::UnknownPackage))?;
        let facts = self
            .platform
            .catalog()
            .current_of(&package)
            .cloned()
            .ok_or_else(|| refuse(ErrorCode::UnknownPackage))?;
        let view = self.profile_view(caller, query.profile_id).await?;
        let install = view
            .installs
            .iter()
            .find(|installed| installed.install.package_id == package)
            .map(|installed| installed.install.clone());
        let wants = |section| query.include.contains(&section);
        let permissions = if wants(ReadSection::Permissions) {
            let granted: Vec<String> = match &install {
                Some(install) => sqlx::query_scalar!(
                    r#"SELECT capability FROM extension_grants
                       WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL"#,
                    install.id.0
                )
                .fetch_all(self.platform.pool())
                .await
                .map_err(|_| refuse(ErrorCode::HostUnavailable))?,
                None => Vec::new(),
            };
            Some(
                facts
                    .requested_permissions
                    .iter()
                    .map(|permission| PermissionView {
                        capability: permission.capability.clone(),
                        granted: granted.contains(&permission.capability),
                        reason: format!("perm_{}_reason", permission.capability.replace('.', "_")),
                    })
                    .collect(),
            )
        } else {
            None
        };
        let agent_tools = wants(ReadSection::AgentTools).then(|| {
            let version = install
                .as_ref()
                .map_or(&facts.version, |install| &install.active_version);
            self.platform
                .catalog()
                .agent_tool_declarations_of(&package, version)
        });
        let id = package.as_str();
        Ok(PackageDetails {
            package_id: id.to_owned(),
            title: id.to_owned(),
            summary: String::new(),
            publisher: id.split('.').next().unwrap_or_default().to_owned(),
            license: String::new(),
            versions: wants(ReadSection::Versions)
                .then(|| self.platform.catalog().versions_of(&package)),
            parts: wants(ReadSection::Parts).then(|| match &install {
                Some(install) => part_views(install, Some(&facts)),
                None => facts
                    .parts
                    .iter()
                    .map(|part| PartView {
                        part_id: part.as_str().to_owned(),
                        kinds: Vec::new(),
                        enabled: false,
                    })
                    .collect(),
            }),
            permissions,
            agent_tools,
            readme: None,
            untrusted: true,
        })
    }

    async fn list(
        &self,
        caller: &Caller,
        query: ListQuery,
    ) -> Result<ProfileInstalls, ManagementError> {
        let view = self.profile_view(caller, query.profile_id).await?;
        let items = view
            .installs
            .iter()
            .map(|installed| &installed.install)
            .filter(|install| match query.state {
                None => true,
                Some(InstallFilter::Enabled) => install.enabled,
                Some(InstallFilter::Disabled) => !install.enabled,
                Some(InstallFilter::NeedsAttention) => {
                    install.state == InstallState::NeedsAttention
                }
                Some(InstallFilter::RestartPending) => install.restart_scope.is_some(),
            })
            .map(|install| InstallView {
                package_id: install.package_id.as_str().to_owned(),
                active_version: install.active_version.as_str().to_owned(),
                state: install.state.as_str().to_owned(),
                enabled: install.enabled,
                parts: part_views(
                    install,
                    self.platform.catalog().current_of(&install.package_id),
                ),
            })
            .collect();
        Ok(ProfileInstalls {
            profile_id: view.profile.id.0,
            revision: i64::try_from(view.profile.revision).unwrap_or(i64::MAX),
            items,
        })
    }

    async fn health(
        &self,
        caller: &Caller,
        query: HealthQuery,
    ) -> Result<HealthReport, ManagementError> {
        let view = self.profile_view(caller, query.profile_id).await?;
        let mut items = Vec::new();
        for installed in &view.installs {
            let install = &installed.install;
            if query
                .package_id
                .as_deref()
                .is_some_and(|package| install.package_id.as_str() != package)
            {
                continue;
            }
            // Lease counts are read to fail closed on storage errors; the agent record carries no lease field.
            lease_counts(&self.platform, install.id.0)
                .await
                .map_err(|_| refuse(ErrorCode::HostUnavailable))?;
            let tools = self.tools.counts(install.package_id.as_str());
            let saved_state = install.state.as_str().to_owned();
            let enabled_packages: std::collections::BTreeSet<String> = view
                .installs
                .iter()
                .filter(|item| item.install.enabled)
                .map(|item| item.install.package_id.as_str().to_owned())
                .collect();
            let deps = self
                .platform
                .catalog()
                .dependencies_of(&install.package_id, &install.active_version);
            let activation_state = crate::domain::dependencies::activation_state_for(
                &saved_state,
                install.enabled,
                deps,
                &enabled_packages,
            )
            .to_owned();
            let dependency_edges =
                crate::domain::dependencies::dependency_edges(deps, &enabled_packages)
                    .into_iter()
                    .map(
                        |edge| crate::inbound::agent_tools::ports::DependencyEdgeView {
                            to_package: edge.to_package,
                            optional: edge.optional,
                            satisfied: edge.satisfied,
                        },
                    )
                    .collect();
            items.push(HealthRecord {
                install_id: install.id.0,
                package_id: install.package_id.as_str().to_owned(),
                state: saved_state.clone(),
                saved_state,
                activation_state,
                enabled: install.enabled,
                status: if install.state == InstallState::NeedsAttention {
                    "failed".to_owned()
                } else {
                    "ok".to_owned()
                },
                // A declared tool without a live handler is reported, never offered to the agent.
                last_error_code: (tools.missing > 0).then_some(ErrorCode::HandlerMissing),
                activation_ms: None,
                chunk_bytes: None,
                last_crash_report: None,
                dependency_edges,
                registrations: RegistrationCounts {
                    agent_tools: tools.live,
                    ..RegistrationCounts::default()
                },
            });
        }
        Ok(HealthReport { items })
    }

    async fn plan(&self, caller: &Caller, request: PlanRequest) -> Result<Plan, ManagementError> {
        let changes = request
            .changes
            .into_iter()
            .map(domain_change)
            .collect::<Result<Vec<_>, _>>()?;
        let plan = self
            .platform
            .lifecycle()
            .plan(
                &actor(&caller.user_id, kind_of(caller)),
                request.profile_id.map(ProfileId),
                changes,
            )
            .await
            .map_err(failure)?;
        Ok(Plan {
            plan_id: plan.plan_id.0,
            digest: plan.digest.as_str().to_owned(),
            changes: plan.changes.iter().map(wire_change).collect(),
            effect: PlanEffect {
                permissions_added: plan_additions(&plan)
                    .into_iter()
                    .map(|(_, capability, _)| capability)
                    .collect(),
                permissions_removed: Vec::new(),
                widens: plan.consent == ConsentNeed::Required,
                removal_consequences: consequences(&plan),
                blocked_by: plan
                    .effect
                    .blocked_by
                    .iter()
                    .map(|blocked| blocked.code)
                    .collect(),
            },
            consent: match plan.consent {
                ConsentNeed::Required => WireConsent::Required,
                ConsentNeed::NotRequired => WireConsent::NotRequired,
            },
            expires_at: plan.expires_at.to_rfc3339(),
        })
    }

    async fn apply(
        &self,
        caller: &Caller,
        request: ApplyRequest,
    ) -> Result<ApplyOutcome, ManagementError> {
        let outcome = self
            .platform
            .lifecycle()
            .apply(
                &actor(&caller.user_id, kind_of(caller)),
                OperationId(request.plan_id),
                &PlanDigest::from_hex(request.digest),
            )
            .await
            .map_err(failure)?;
        let operation_id = outcome.operation_id.0;
        let code = outcome.code.unwrap_or(ErrorCode::HostUnavailable);
        Ok(match outcome.application {
            DomainApplication::Applied => ApplyOutcome::Applied {
                operation_id,
                changed: outcome.changed,
            },
            DomainApplication::RestartPending => ApplyOutcome::RestartPending {
                operation_id,
                scope: outcome
                    .restart_scope
                    .map(|scope| scope.as_str().to_owned())
                    .unwrap_or_default(),
            },
            // No review queue exists yet, so a missing review id is a refusal with the consent code.
            DomainApplication::ConfirmationRequired => match outcome.review_id {
                Some(review_id) => ApplyOutcome::ConfirmationRequired {
                    review_id,
                    plan_id: operation_id,
                },
                None => ApplyOutcome::Refused {
                    code: ErrorCode::ConsentMissing,
                },
            },
            DomainApplication::Refused => ApplyOutcome::Refused { code },
            DomainApplication::Failed => ApplyOutcome::Failed {
                operation_id,
                code,
                restored: outcome.restored.unwrap_or(false),
            },
            DomainApplication::Cancelled => ApplyOutcome::Cancelled { operation_id },
            DomainApplication::Unknown => ApplyOutcome::Unknown { operation_id },
        })
    }

    async fn revoke(
        &self,
        caller: &Caller,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, ManagementError> {
        let view = self.profile_view(caller, request.profile_id).await?;
        let outcome = revoke_install(
            &self.platform,
            &authority_actor(&caller.user_id, kind_of(caller), caller.session_id),
            view.profile.id.0,
            &request.package_id,
            request.operation_id,
            &request.capabilities,
        )
        .await
        .map_err(refuse)?;
        Ok(RevokeOutcome {
            revoked: outcome
                .capabilities
                .iter()
                .map(|capability| capability.as_str().to_owned())
                .collect(),
            stopped: outcome
                .stopping_leases
                .iter()
                .map(|lease| StoppedLease {
                    lease_id: lease.0,
                    cleanup: "started".to_owned(),
                })
                .collect(),
        })
    }

    async fn delete_data(
        &self,
        caller: &Caller,
        request: DeleteDataRequest,
    ) -> Result<DeleteDataOutcome, ManagementError> {
        // The lifecycle refuses a program; no review queue mints `confirm_token` yet, so it is not read.
        let package = package_id(&request.package_id).map_err(refuse)?;
        let removal = self
            .platform
            .lifecycle()
            .delete_data(
                &actor(&caller.user_id, kind_of(caller)),
                request.profile_id.map(ProfileId),
                &package,
            )
            .await
            .map_err(failure)?;
        Ok(DeleteDataOutcome {
            deleted: vec![
                DeletedClass {
                    kind: "shared".to_owned(),
                    count: removal.rows.shared,
                },
                DeletedClass {
                    kind: "user".to_owned(),
                    count: removal.rows.user,
                },
                DeletedClass {
                    kind: "snapshot".to_owned(),
                    count: removal.rows.snapshot,
                },
            ],
        })
    }

    async fn package_tools(
        &self,
        caller: &Caller,
    ) -> Result<Vec<PackageToolRegistration>, ManagementError> {
        // Safe mode: the turn gets no package tool.
        if self
            .platform
            .store()
            .active(&UserId::new(caller.user_id.as_ref()))
            .await
            .map_err(safe_mode_failure)?
            .is_some()
        {
            return Ok(Vec::new());
        }
        let view = self.profile_view(caller, None).await?;
        Ok(view
            .installs
            .iter()
            .flat_map(|installed| {
                self.tools
                    .registrations(&caller.user_id, &installed.install)
            })
            .collect())
    }

    async fn validate_tool_input(
        &self,
        registration: &PackageToolRegistration,
        input: &serde_json::Value,
    ) -> Result<(), ManagementError> {
        self.tools.validate(registration, input)
    }

    async fn package_agent_context(
        &self,
        caller: &Caller,
    ) -> Result<PackageAgentContext, ManagementError> {
        let view = self.profile_view(caller, None).await?;
        let catalog = self.platform.catalog();
        Ok(profile_agent_context(view.installs.iter().filter_map(
            |installed| {
                let install = &installed.install;
                catalog
                    .agent_context_of(&install.package_id, &install.active_version)
                    .map(|decl| (install, decl))
            },
        )))
    }

    async fn run_package_tool(
        &self,
        caller: &Caller,
        call: PackageToolCall<'_>,
    ) -> Result<PackageToolResult, ManagementError> {
        let registration = call.registration;
        if registration.user_id != caller.user_id {
            return Err(refuse(ErrorCode::Forbidden));
        }
        let result = self
            .tools
            .run(
                registration,
                HandlerCall {
                    user_id: &caller.user_id,
                    profile_id: registration.profile_id,
                    install_id: registration.install_id,
                    session_id: caller.session_id,
                    call_id: call.call_id,
                    input: call.input,
                },
            )
            .await;
        // The `call` row carries the outcome code and never the arguments or the result.
        let mut entry = AuditEntry::new(Utc::now(), AuditAction::Call);
        entry.actor = Some(caller.user_id.clone());
        entry.install = Some(InstallId(registration.install_id));
        entry.profile = Some(AuthorityProfileId(registration.profile_id));
        entry.package = AuthorityPackageId::parse(&registration.package_id).ok();
        entry.result_code = Some(match &result {
            Ok(_) => "ok",
            Err(error) => error.code.as_str(),
        });
        if self.platform.authority().record(entry).await.is_err() {
            tracing::warn!("extension tool call audit row was not written");
        }
        result
    }

    async fn surfaces(
        &self,
        caller: &Caller,
        query: SurfacesQuery,
    ) -> Result<SurfacesReport, ManagementError> {
        let catalog = extension_manifest::surface_catalog();
        if self
            .platform
            .store()
            .active(&UserId::new(caller.user_id.as_ref()))
            .await
            .map_err(safe_mode_failure)?
            .is_some()
        {
            return Ok(SurfacesReport {
                catalog,
                slot_holders: std::collections::BTreeMap::new(),
                enabled_packages: Vec::new(),
                safe_mode: true,
            });
        }
        let view = self.profile_view(caller, query.profile_id).await?;
        let mut enabled_installs: Vec<&models::Install> = view
            .installs
            .iter()
            .map(|installed| &installed.install)
            .filter(|install| {
                install.enabled
                    && install.removed_at.is_none()
                    && install.state == InstallState::Installed
            })
            .collect();
        enabled_installs.sort_by(|left, right| left.package_id.cmp(&right.package_id));
        let platform_catalog = self.platform.catalog();
        let holders = slot_holders(enabled_installs.iter().map(|install| {
            (
                install.package_id.as_str(),
                platform_catalog.slot_claims_of(&install.package_id, &install.active_version),
            )
        }));
        let enabled_packages = enabled_installs
            .into_iter()
            .map(|install| install.package_id.as_str().to_owned())
            .collect();
        Ok(SurfacesReport {
            catalog,
            slot_holders: holders,
            enabled_packages,
            safe_mode: false,
        })
    }

    async fn set_safe_mode(
        &self,
        caller: &Caller,
        on: bool,
    ) -> Result<SafeModeOutcome, ManagementError> {
        let user = UserId::new(caller.user_id.as_ref());
        let kind = kind_of(caller);
        if on {
            let record = safe_mode::enter(
                self.platform.store(),
                &user,
                kind,
                EnterSafeMode {
                    reason: SafeModeReason::Agent,
                    device_id: None,
                    suspects: Vec::new(),
                },
                Utc::now(),
            )
            .await
            .map_err(safe_mode_failure)?;
            return Ok(SafeModeOutcome::On {
                reason: record.reason.as_str().to_owned(),
                suspects: record.suspects,
            });
        }
        match safe_mode::exit(self.platform.store(), &user, kind).await {
            Ok(_) => Ok(SafeModeOutcome::Off),
            Err(Ok(ExitRefusal::ConfirmationRequired)) => Ok(SafeModeOutcome::ConfirmationRequired),
            Err(Err(error)) => Err(safe_mode_failure(error)),
        }
    }
}

fn safe_mode_failure(error: models::PortError) -> ManagementError {
    tracing::warn!(error = %error, "extension safe mode storage failed");
    refuse(ErrorCode::HostUnavailable)
}
