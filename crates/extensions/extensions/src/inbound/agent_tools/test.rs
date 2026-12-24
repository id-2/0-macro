//! Agent tool surface against an in-memory service and decision function.
//! Success, negative and cleanup cases of contract section 15; no sleeps.

use std::collections::BTreeSet;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use ai_toolset::{RequestContext, ToolAnnotated, ToolKind, ToolSet};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::json;
use uuid::Uuid;

use super::events::{EVENT_NAMES, EventEnvelope, PackageEvent, is_subscribable, is_well_formed};
use super::management::{
    ApplyExtensionChange, DeleteExtensionData, DraftExtension, ExtensionAgentToolContext,
    ListProfileExtensions, MANAGEMENT_TOOLS, PlanExtensionChange, ReadExtension,
    ReadExtensionHealth, ReadExtensionSurfaces, RevokeExtensionPermissions, SearchExtensions,
    SetExtensionSafeMode, management_toolset,
};
use super::package_tools::{
    ExtensionToolSet, MAX_RESULT_TEXT_BYTES, PackageToolSource, cut, package_tool_name,
};
use super::ports::*;

const PACKAGE: &str = "rox.work-progress";
const TOOL: &str = "progress-tree";
const TOOL_NAME: &str = "ext__rox_work_progress__progress_tree";

fn user(email: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(format!("macro|{email}")).unwrap()
}

fn owner() -> RoxUserIdStr<'static> {
    user("owner@example.com")
}

fn member() -> RoxUserIdStr<'static> {
    user("member@example.com")
}

/// One install of the fake.
#[derive(Clone)]
struct Install {
    user_id: RoxUserIdStr<'static>,
    profile_id: Uuid,
    install_id: Uuid,
    enabled: bool,
    generation: i64,
    authority_epoch: i64,
    grants: BTreeSet<String>,
}

#[derive(Default)]
struct State {
    installs: Vec<Install>,
    callers: Vec<Caller>,
    handler_runs: Vec<Uuid>,
    applied: Vec<ApplyRequest>,
    decisions: Vec<PackageToolFacts>,
    profile_writes: u32,
    next_text: String,
    next_data: Option<serde_json::Value>,
    safe_mode: bool,
}

/// Fake service and decision function over one shared state, with the
/// contract's rules for programs and consent.
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

impl Fake {
    fn with_install(user_id: RoxUserIdStr<'static>) -> (Self, Uuid) {
        let fake = Self::default();
        let install_id = Uuid::now_v7();
        fake.0.lock().unwrap().installs.push(Install {
            user_id,
            profile_id: Uuid::now_v7(),
            install_id,
            enabled: true,
            generation: 1,
            authority_epoch: 1,
            grants: ["sessions.read".to_owned()].into(),
        });
        fake.0.lock().unwrap().next_text = "3 of 5 tasks done".to_owned();
        (fake, install_id)
    }

    fn disable(&self, install_id: Uuid) {
        let mut state = self.0.lock().unwrap();
        let install = state
            .installs
            .iter_mut()
            .find(|install| install.install_id == install_id)
            .unwrap();
        install.enabled = false;
        install.generation += 1;
    }

    fn enable(&self, install_id: Uuid) {
        let mut state = self.0.lock().unwrap();
        let install = state
            .installs
            .iter_mut()
            .find(|install| install.install_id == install_id)
            .unwrap();
        install.enabled = true;
        install.generation += 1;
    }

    fn revoke_grant(&self, install_id: Uuid, capability: &str) {
        let mut state = self.0.lock().unwrap();
        let install = state
            .installs
            .iter_mut()
            .find(|install| install.install_id == install_id)
            .unwrap();
        install.grants.remove(capability);
        install.authority_epoch += 1;
    }

    fn handler_runs(&self) -> usize {
        self.0.lock().unwrap().handler_runs.len()
    }

    fn decisions(&self) -> usize {
        self.0.lock().unwrap().decisions.len()
    }

    fn management(&self) -> Arc<dyn ExtensionManagement> {
        Arc::new(self.clone())
    }

    fn decision(&self) -> Arc<dyn HostToolDecision> {
        Arc::new(self.clone())
    }

    fn tool_context(&self) -> ExtensionAgentToolContext {
        ExtensionAgentToolContext::new(self.management()).with_session(Some(Uuid::now_v7()))
    }
}

fn unused<T>() -> Result<T, ManagementError> {
    Err(ManagementError::new(
        ErrorCode::parse("not_found").expect("code"),
        "unused in this test",
    ))
}

#[async_trait::async_trait]
impl ExtensionManagement for Fake {
    async fn search(
        &self,
        caller: &Caller,
        _: SearchQuery,
    ) -> Result<SearchResult, ManagementError> {
        self.0.lock().unwrap().callers.push(caller.clone());
        Ok(SearchResult {
            items: Vec::new(),
            total: 0,
            shown: 0,
            untrusted: true,
        })
    }

    async fn read(&self, _: &Caller, _: ReadQuery) -> Result<PackageDetails, ManagementError> {
        unused()
    }

    async fn list(
        &self,
        caller: &Caller,
        _: ListQuery,
    ) -> Result<ProfileInstalls, ManagementError> {
        let state = self.0.lock().unwrap();
        let profile_id = state
            .installs
            .iter()
            .find(|install| install.user_id == caller.user_id)
            .map_or_else(Uuid::nil, |install| install.profile_id);
        Ok(ProfileInstalls {
            profile_id,
            revision: 1,
            items: Vec::new(),
        })
    }

    async fn health(&self, _: &Caller, _: HealthQuery) -> Result<HealthReport, ManagementError> {
        unused()
    }

    async fn surfaces(
        &self,
        caller: &Caller,
        _: SurfacesQuery,
    ) -> Result<SurfacesReport, ManagementError> {
        let mut state = self.0.lock().unwrap();
        state.callers.push(caller.clone());
        let catalog = extension_manifest::surface_catalog();
        if state.safe_mode {
            return Ok(SurfacesReport {
                catalog,
                slot_holders: std::collections::BTreeMap::new(),
                enabled_packages: Vec::new(),
                safe_mode: true,
            });
        }
        let has_enabled = state
            .installs
            .iter()
            .any(|install| install.user_id == caller.user_id && install.enabled);
        let mut slot_holders = std::collections::BTreeMap::new();
        let mut enabled_packages = Vec::new();
        if has_enabled {
            slot_holders.insert(
                "chat-code-block".to_owned(),
                format!("{PACKAGE}/code-block"),
            );
            enabled_packages.push(PACKAGE.to_owned());
        }
        Ok(SurfacesReport {
            catalog,
            slot_holders,
            enabled_packages,
            safe_mode: false,
        })
    }

    async fn plan(&self, caller: &Caller, request: PlanRequest) -> Result<Plan, ManagementError> {
        self.0.lock().unwrap().callers.push(caller.clone());
        let widens = request
            .changes
            .iter()
            .any(|change| change.kind == ChangeKind::Grant);
        Ok(Plan {
            plan_id: Uuid::now_v7(),
            digest: "sha256:plan".to_owned(),
            changes: request.changes,
            effect: PlanEffect {
                permissions_added: if widens {
                    vec!["tasks.write".to_owned()]
                } else {
                    Vec::new()
                },
                permissions_removed: Vec::new(),
                widens,
                removal_consequences: Vec::new(),
                blocked_by: Vec::new(),
            },
            consent: if widens {
                ConsentNeed::Required
            } else {
                ConsentNeed::NotRequired
            },
            expires_at: "2026-12-11T10:10:00Z".to_owned(),
        })
    }

    /// The contract rule: a program without a consent row gets
    /// `confirmation_required` and nothing changes.
    async fn apply(
        &self,
        caller: &Caller,
        request: ApplyRequest,
    ) -> Result<ApplyOutcome, ManagementError> {
        let mut state = self.0.lock().unwrap();
        state.callers.push(caller.clone());
        state.applied.push(request.clone());
        Ok(match caller.kind {
            CallerKind::Program => ApplyOutcome::ConfirmationRequired {
                review_id: Uuid::now_v7(),
                plan_id: request.plan_id,
            },
            CallerKind::Person => {
                state.profile_writes += 1;
                ApplyOutcome::Applied {
                    operation_id: request.plan_id,
                    changed: true,
                }
            }
        })
    }

    async fn revoke(
        &self,
        caller: &Caller,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, ManagementError> {
        self.0.lock().unwrap().callers.push(caller.clone());
        let install_id = self
            .0
            .lock()
            .unwrap()
            .installs
            .iter()
            .find(|install| install.user_id == caller.user_id)
            .map(|install| install.install_id)
            .ok_or_else(|| {
                ManagementError::new(
                    ErrorCode::parse("not_installed").expect("code"),
                    "Nothing to revoke.",
                )
            })?;
        for capability in &request.capabilities {
            self.revoke_grant(install_id, capability);
        }
        Ok(RevokeOutcome {
            revoked: request.capabilities,
            stopped: Vec::new(),
        })
    }

    async fn delete_data(
        &self,
        caller: &Caller,
        _: DeleteDataRequest,
    ) -> Result<DeleteDataOutcome, ManagementError> {
        self.0.lock().unwrap().callers.push(caller.clone());
        Err(ManagementError::new(
            codes::CONSENT_MISSING,
            "Ask the user to confirm the deletion in the app.",
        ))
    }

    async fn package_tools(
        &self,
        caller: &Caller,
    ) -> Result<Vec<PackageToolRegistration>, ManagementError> {
        let state = self.0.lock().unwrap();
        Ok(state
            .installs
            .iter()
            .filter(|install| {
                install.user_id == caller.user_id && install.enabled && !state.safe_mode
            })
            .map(|install| PackageToolRegistration {
                user_id: install.user_id.clone(),
                profile_id: install.profile_id,
                install_id: install.install_id,
                package_id: PACKAGE.to_owned(),
                version: "1.0.0".to_owned(),
                contribution_id: TOOL.to_owned(),
                generation: install.generation,
                authority_epoch: install.authority_epoch,
                description: "Show the progress tree of a session".to_owned(),
                input_schema: json!({
                    "type": "object",
                    "properties": { "sessionId": { "type": "string" } },
                    "required": ["sessionId"]
                }),
                hint: ToolHint::Readonly,
                always_listed: false,
                requires: vec!["sessions.read".to_owned()],
                max_result_bytes: 64,
            })
            .collect())
    }

    async fn validate_tool_input(
        &self,
        _: &PackageToolRegistration,
        input: &serde_json::Value,
    ) -> Result<(), ManagementError> {
        if input
            .get("sessionId")
            .and_then(serde_json::Value::as_str)
            .is_some()
        {
            Ok(())
        } else {
            Err(ManagementError {
                code: codes::INVALID_INPUT,
                pointer: Some("/sessionId".to_owned()),
                next_step: "Pass sessionId as a string.".to_owned(),
            })
        }
    }

    async fn run_package_tool(
        &self,
        _: &Caller,
        call: PackageToolCall<'_>,
    ) -> Result<PackageToolResult, ManagementError> {
        let mut state = self.0.lock().unwrap();
        state.handler_runs.push(call.call_id);
        Ok(PackageToolResult {
            text: state.next_text.clone(),
            data: state.next_data.clone(),
        })
    }

    async fn set_safe_mode(
        &self,
        caller: &Caller,
        on: bool,
    ) -> Result<SafeModeOutcome, ManagementError> {
        let mut state = self.0.lock().unwrap();
        state.callers.push(caller.clone());
        if on {
            state.safe_mode = true;
            return Ok(SafeModeOutcome::On {
                reason: "agent".to_owned(),
                suspects: Vec::new(),
            });
        }
        if caller.kind == CallerKind::Program {
            return Ok(SafeModeOutcome::ConfirmationRequired);
        }
        state.safe_mode = false;
        Ok(SafeModeOutcome::Off)
    }
}

impl HostToolDecision for Fake {
    fn decide<'a>(
        &'a self,
        facts: &'a PackageToolFacts,
    ) -> Pin<Box<dyn Future<Output = ToolDecision> + Send + 'a>> {
        Box::pin(async move {
            let mut state = self.0.lock().unwrap();
            state.decisions.push(facts.clone());
            let refuse = |code: ErrorCode| ToolDecision::Refuse { code };
            let Some(install) = state
                .installs
                .iter()
                .find(|install| install.install_id == facts.install_id)
            else {
                return refuse(codes::NOT_FOUND);
            };
            if install.user_id != facts.user_id || install.profile_id != facts.profile_id {
                return refuse(codes::NOT_FOUND);
            }
            if !install.enabled || install.generation != facts.generation {
                return refuse(codes::DEACTIVATED);
            }
            if install.authority_epoch != facts.authority_epoch {
                return refuse(codes::PERMISSION_REVOKED);
            }
            if !facts
                .requires
                .iter()
                .all(|capability| install.grants.contains(capability))
            {
                return refuse(codes::PERMISSION_DENIED);
            }
            ToolDecision::Run
        })
    }
}

async fn listing(fake: &Fake, user_id: RoxUserIdStr<'static>) -> ExtensionToolSet {
    ExtensionToolSet::for_caller(
        fake.management(),
        fake.decision(),
        user_id,
        Some(Uuid::now_v7()),
    )
    .await
    .unwrap()
}

async fn call_package(
    tools: &ExtensionToolSet,
    user_id: RoxUserIdStr<'static>,
    arguments: serde_json::Value,
) -> Result<ai_toolset::ToolResult<serde_json::Value>, ai_toolset::ToolSetError> {
    ToolSet::<()>::try_tool_call(
        tools,
        (),
        RequestContext::new(user_id),
        TOOL_NAME,
        &arguments,
    )
    .await
}

// ---------------------------------------------------------------------------
// Management tools
// ---------------------------------------------------------------------------

#[test]
fn every_management_tool_declares_its_contract_class() {
    let declared = [
        <SearchExtensions as ToolAnnotated>::ANNOTATIONS.kind,
        <ReadExtension as ToolAnnotated>::ANNOTATIONS.kind,
        <ListProfileExtensions as ToolAnnotated>::ANNOTATIONS.kind,
        <ReadExtensionHealth as ToolAnnotated>::ANNOTATIONS.kind,
        <ReadExtensionSurfaces as ToolAnnotated>::ANNOTATIONS.kind,
        <PlanExtensionChange as ToolAnnotated>::ANNOTATIONS.kind,
        <ApplyExtensionChange as ToolAnnotated>::ANNOTATIONS.kind,
        <RevokeExtensionPermissions as ToolAnnotated>::ANNOTATIONS.kind,
        <DeleteExtensionData as ToolAnnotated>::ANNOTATIONS.kind,
        <SetExtensionSafeMode as ToolAnnotated>::ANNOTATIONS.kind,
        <DraftExtension as ToolAnnotated>::ANNOTATIONS.kind,
    ];
    let expected: Vec<ToolKind> = MANAGEMENT_TOOLS.iter().map(|(_, kind)| *kind).collect();
    assert_eq!(declared.to_vec(), expected);
    assert_eq!(
        expected
            .iter()
            .filter(|kind| **kind == ToolKind::ReadOnly)
            .count(),
        5
    );
    // A plan writes an operation row, so it is never read-only.
    assert_eq!(
        <PlanExtensionChange as ToolAnnotated>::ANNOTATIONS.kind,
        ToolKind::Additive
    );
    assert_eq!(
        <DraftExtension as ToolAnnotated>::ANNOTATIONS.kind,
        ToolKind::Additive
    );
    assert_eq!(
        expected
            .iter()
            .filter(|kind| **kind == ToolKind::Destructive)
            .count(),
        4
    );
    let toolset = management_toolset();
    for (name, _) in MANAGEMENT_TOOLS {
        assert!(toolset.tools.contains_key(name), "{name} is not registered");
    }
    assert_eq!(toolset.tools.len(), 11);
}

#[tokio::test]
async fn an_agent_enters_safe_mode_and_cannot_leave_it() {
    let (fake, _) = Fake::with_install(owner());
    assert_eq!(listing(&fake, owner()).await.names().count(), 1);
    let toolset = management_toolset();

    let on = toolset
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "SetExtensionSafeMode",
            &json!({ "on": true }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(on["status"], "on");
    assert_eq!(on["reason"], "agent");
    // The next turn sees no package tool.
    assert!(listing(&fake, owner()).await.is_empty());

    let off = toolset
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "SetExtensionSafeMode",
            &json!({ "on": false }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(off["status"], "confirmation_required");
    assert!(listing(&fake, owner()).await.is_empty());
    assert!(
        fake.0
            .lock()
            .unwrap()
            .callers
            .iter()
            .all(|caller| caller.kind == CallerKind::Program)
    );
}

#[tokio::test]
async fn plan_then_apply_runs_as_a_program_and_waits_for_a_person() {
    let (fake, _) = Fake::with_install(owner());
    let toolset = management_toolset();
    let plan = toolset
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "PlanExtensionChange",
            &json!({ "changes": [{ "kind": "grant", "packageId": PACKAGE, "capabilities": ["tasks.write"] }] }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(plan["consent"], "required");

    let outcome = toolset
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "ApplyExtensionChange",
            &json!({ "planId": plan["planId"], "digest": plan["digest"] }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outcome["application"], "confirmation_required");
    let state = fake.0.lock().unwrap();
    assert_eq!(state.profile_writes, 0);
    assert!(
        state
            .callers
            .iter()
            .all(|caller| caller.kind == CallerKind::Program && caller.user_id == owner())
    );
    assert_eq!(state.applied.len(), 1);
}

#[tokio::test]
async fn a_tool_argument_never_grants_consent_or_names_a_user() {
    let (fake, _) = Fake::with_install(owner());
    let toolset = management_toolset();
    for arguments in [
        json!({ "planId": Uuid::now_v7(), "digest": "sha256:plan", "consent": true }),
        json!({ "planId": Uuid::now_v7(), "digest": "sha256:plan", "consentId": Uuid::now_v7() }),
        json!({ "planId": Uuid::now_v7(), "digest": "sha256:plan", "userId": "macro|member@example.com" }),
    ] {
        let result = toolset
            .try_tool_call(
                fake.tool_context(),
                RequestContext::new(owner()),
                "ApplyExtensionChange",
                &arguments,
            )
            .await;
        assert!(
            matches!(result, Err(ai_toolset::ToolSetError::Deserialization(_))),
            "{arguments} was accepted"
        );
    }
    assert!(fake.0.lock().unwrap().applied.is_empty());
}

#[tokio::test]
async fn delete_data_without_a_person_token_is_refused_with_a_next_step() {
    let (fake, _) = Fake::with_install(owner());
    let error = management_toolset()
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "DeleteExtensionData",
            &json!({ "packageId": PACKAGE, "confirmToken": "made-up" }),
        )
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("consent_missing: "));
}

#[tokio::test]
async fn listing_writes_no_profile_row() {
    let (fake, _) = Fake::with_install(owner());
    for _ in 0..10 {
        management_toolset()
            .try_tool_call(
                fake.tool_context(),
                RequestContext::new(owner()),
                "ListProfileExtensions",
                &json!({}),
            )
            .await
            .unwrap()
            .unwrap();
    }
    assert_eq!(fake.0.lock().unwrap().profile_writes, 0);
}

// ---------------------------------------------------------------------------
// Package tools: success
// ---------------------------------------------------------------------------

#[test]
fn names_follow_the_contract() {
    assert_eq!(package_tool_name(PACKAGE, TOOL).as_deref(), Some(TOOL_NAME));
    assert_eq!(
        package_tool_name("rox.team-tasks", "delegate").as_deref(),
        Some("ext__rox_team_tasks__delegate")
    );
    assert_eq!(package_tool_name("rox.team-tasks", &"x".repeat(60)), None);
    assert_eq!(package_tool_name("rox.team-tasks", "Delegate"), None);
    assert_eq!(package_tool_name("rox.team-tasks", ""), None);
}

#[tokio::test]
async fn enabled_package_tool_is_listed_and_runs_after_the_decision() {
    let (fake, install_id) = Fake::with_install(owner());
    let tools = listing(&fake, owner()).await;
    let catalog = ToolSet::<()>::searchable_catalog(&tools);
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].name, TOOL_NAME);
    assert!(ToolSet::<()>::request_schemas(&tools).is_none());

    let result = call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result["text"], "3 of 5 tasks done");
    assert_eq!(fake.handler_runs(), 1);
    let state = fake.0.lock().unwrap();
    assert_eq!(state.decisions.len(), 1);
    assert_eq!(state.decisions[0].install_id, install_id);
    assert_eq!(
        state.decisions[0].requires,
        vec!["sessions.read".to_owned()]
    );
    assert_eq!(state.decisions[0].tool_call_id, state.handler_runs[0]);
}

#[test]
fn results_are_cut_to_their_limits() {
    let long = PackageToolResult {
        text: "é".repeat(3000),
        data: None,
    };
    let cut_text = cut(long, 64).text;
    assert!(cut_text.len() <= MAX_RESULT_TEXT_BYTES);
    assert!(cut_text.chars().all(|c| c == 'é'));

    let big = PackageToolResult {
        text: "ok".to_owned(),
        data: Some(json!({ "rows": "x".repeat(100) })),
    };
    let cut_data = cut(big, 64);
    assert_eq!(cut_data.data, None);
    assert!(cut_data.text.starts_with("ok"));
}

// ---------------------------------------------------------------------------
// Package tools: negative
// ---------------------------------------------------------------------------

#[tokio::test]
async fn disabled_package_tool_is_refused_and_disappears_from_the_next_listing() {
    let (fake, install_id) = Fake::with_install(owner());
    let tools = listing(&fake, owner()).await;
    fake.disable(install_id);

    let error = call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("deactivated: "));
    assert_eq!(fake.handler_runs(), 0);

    let next = listing(&fake, owner()).await;
    assert!(next.is_empty());
    assert!(matches!(
        call_package(&next, owner(), json!({ "sessionId": "s-1" })).await,
        Err(ai_toolset::ToolSetError::NotFound(_))
    ));
    assert_eq!(fake.handler_runs(), 0);
}

#[tokio::test]
async fn revoked_permission_refuses_the_call_before_the_handler() {
    let (fake, _) = Fake::with_install(owner());
    let tools = listing(&fake, owner()).await;
    let revoked = management_toolset()
        .try_tool_call(
            fake.tool_context(),
            RequestContext::new(owner()),
            "RevokeExtensionPermissions",
            &json!({ "packageId": PACKAGE, "capabilities": ["sessions.read"] }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(revoked["revoked"], json!(["sessions.read"]));

    let error = call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("permission_revoked: "));
    assert_eq!(fake.handler_runs(), 0);

    // A fresh listing at the new epoch still lacks the grant.
    let relisted = listing(&fake, owner()).await;
    let error = call_package(&relisted, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("permission_denied: "));
    assert_eq!(fake.handler_runs(), 0);
}

#[tokio::test]
async fn another_profile_never_sees_or_calls_the_tool() {
    let (fake, _) = Fake::with_install(owner());
    // The member has no install: an empty listing.
    assert!(listing(&fake, member()).await.is_empty());

    // The owner's listing, called with the member's resolved account.
    let tools = listing(&fake, owner()).await;
    let error = call_package(&tools, member(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("not_found: "));
    assert_eq!(fake.decisions(), 0);
    assert_eq!(fake.handler_runs(), 0);
}

#[tokio::test]
async fn invalid_arguments_stop_before_the_decision() {
    let (fake, _) = Fake::with_install(owner());
    let tools = listing(&fake, owner()).await;
    let error = call_package(&tools, owner(), json!({ "sessionId": 7 }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(
        error
            .description
            .starts_with("invalid_input at /sessionId: ")
    );
    assert!(!error.description.contains('7'));
    assert_eq!(fake.decisions(), 0);
    assert_eq!(fake.handler_runs(), 0);
}

#[tokio::test]
async fn a_held_call_does_not_run() {
    struct Holds;
    impl HostToolDecision for Holds {
        fn decide<'a>(
            &'a self,
            _: &'a PackageToolFacts,
        ) -> Pin<Box<dyn Future<Output = ToolDecision> + Send + 'a>> {
            Box::pin(async {
                ToolDecision::Hold {
                    reason: "owner_approval".to_owned(),
                }
            })
        }
    }
    let (fake, _) = Fake::with_install(owner());
    let tools = ExtensionToolSet::for_caller(fake.management(), Arc::new(Holds), owner(), None)
        .await
        .unwrap();
    let error = call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.description.starts_with("consent_missing: "));
    assert_eq!(fake.handler_runs(), 0);
}

// ---------------------------------------------------------------------------
// Package tools: cleanup
// ---------------------------------------------------------------------------

#[tokio::test]
async fn disable_leaves_zero_tools_and_reenable_lists_one_again() {
    let (fake, install_id) = Fake::with_install(owner());
    let source = PackageToolSource::new(fake.management(), fake.decision());
    assert!(source.for_turn(owner(), None).await.is_some());

    fake.disable(install_id);
    assert!(source.for_turn(owner(), None).await.is_none());

    fake.enable(install_id);
    let tools = source.for_turn(owner(), None).await.unwrap();
    assert_eq!(tools.names().collect::<Vec<_>>(), vec![TOOL_NAME]);
    // The new listing carries the new generation and runs.
    call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fake.handler_runs(), 1);
}

/// A session scope answered from a fixed table.
struct Scopes(Result<super::SessionToolScope, ManagementError>);

#[async_trait::async_trait]
impl super::SessionToolScopes for Scopes {
    async fn scope(
        &self,
        _session_id: uuid::Uuid,
    ) -> Result<super::SessionToolScope, ManagementError> {
        self.0.clone()
    }
}

#[tokio::test]
async fn a_scoped_session_is_offered_only_the_tools_it_names() {
    use super::SessionToolScope::{All, Only};
    let (fake, _) = Fake::with_install(owner());
    let session = Some(uuid::Uuid::now_v7());
    let offered = |scope| {
        PackageToolSource::new(fake.management(), fake.decision())
            .with_session_scopes(Arc::new(Scopes(scope)))
    };
    let named = offered(Ok(Only([TOOL_NAME.to_owned()].into())))
        .for_turn(owner(), session)
        .await
        .unwrap();
    assert_eq!(named.names().collect::<Vec<_>>(), vec![TOOL_NAME]);
    assert!(
        offered(Ok(All))
            .for_turn(owner(), session)
            .await
            .is_some()
    );
    for scope in [
        Ok(Only(Default::default())),
        Ok(Only(["ext__other__tool".to_owned()].into())),
        Err(ManagementError::new(codes::HOST_UNAVAILABLE, "down")),
    ] {
        assert!(offered(scope).for_turn(owner(), session).await.is_none());
    }
}

#[tokio::test]
async fn cancelled_turn_runs_no_handler() {
    let (fake, _) = Fake::with_install(owner());
    let tools = listing(&fake, owner()).await;
    let request = RequestContext::new(owner());
    request.cancel.cancel();
    let error = ToolSet::<()>::try_tool_call(
        &tools,
        (),
        request,
        TOOL_NAME,
        &json!({ "sessionId": "s-1" }),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert!(
        error
            .description
            .starts_with("cancelled: The turn was cancelled")
    );
    assert_eq!(fake.handler_runs(), 0);
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

#[test]
fn subscribable_events_match_v0_2_contract_without_per_package_hardcoding() {
    let unique: BTreeSet<_> = EVENT_NAMES.iter().collect();
    assert_eq!(unique.len(), 10);
    for name in EVENT_NAMES {
        assert!(is_well_formed(name), "{name}");
    }
    assert!(is_subscribable("session.turn-interrupted"));
    assert!(is_subscribable("session.share-changed"));
    assert!(super::events::is_interrupted_stop_reason("cancelled"));
    assert!(super::events::is_interrupted_stop_reason(
        "runtime_disconnected"
    ));
    assert!(!super::events::is_interrupted_stop_reason("end_turn"));
    assert!(!is_subscribable("task.assigned"));
    assert!(!is_subscribable("session.blocked"));
    assert!(!is_well_formed("Session.opened"));
    assert!(!is_well_formed("session"));
}

#[test]
fn an_envelope_carries_ids_only_and_round_trips() {
    let session = Uuid::now_v7();
    let envelope = EventEnvelope {
        event_id: Uuid::now_v7(),
        occurred_at: "2026-12-11T10:00:00Z".to_owned(),
        event: PackageEvent::TaskLinked {
            task_id: "task-1".to_owned(),
            session_id: session,
        },
    };
    let wire = serde_json::to_value(&envelope).unwrap();
    assert_eq!(wire["name"], "task.linked");
    assert_eq!(wire["payload"]["taskId"], "task-1");
    let mut keys: Vec<_> = wire["payload"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(keys, vec!["sessionId".to_owned(), "taskId".to_owned()]);
    let back: EventEnvelope = serde_json::from_value(wire).unwrap();
    assert_eq!(back, envelope);
    assert_eq!(back.event.name(), "task.linked");
    assert_eq!(back.event.needs(), &["tasks.read", "sessions.read"]);
    assert_eq!(back.event.session_id(), session);
}

// ---------------------------------------------------------------------------
// Internal link between the agent's service and the platform
// ---------------------------------------------------------------------------

const LINK_KEY: &str = "link-test-key";

async fn serve_link(fake: &Fake) -> (String, tokio::task::JoinHandle<()>) {
    use crate::inbound::agent_link::{AGENT_LINK_PREFIX, agent_link_router};
    let router = axum::Router::new().nest(
        AGENT_LINK_PREFIX,
        agent_link_router(fake.management(), fake.decision(), LINK_KEY),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    (format!("http://{address}"), server)
}

fn link_client(url: &str, key: &str) -> Arc<crate::outbound::agent_link::AgentLinkClient> {
    Arc::new(crate::outbound::agent_link::AgentLinkClient::new(url, key))
}

#[tokio::test]
async fn the_link_lists_and_runs_a_package_tool_and_decides_again_on_the_server() {
    let (fake, install_id) = Fake::with_install(owner());
    let (url, server) = serve_link(&fake).await;
    let client = link_client(&url, LINK_KEY);
    let source = PackageToolSource::new(client.clone(), client);
    let tools = source.for_turn(owner(), None).await.unwrap();
    assert_eq!(tools.names().collect::<Vec<_>>(), vec![TOOL_NAME]);

    let result = call_package(&tools, owner(), json!({ "sessionId": "s-1" }))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result["text"], "3 of 5 tasks done");
    assert_eq!(fake.handler_runs(), 1);
    // The client's decision and the server's own decision before the handler.
    assert_eq!(fake.decisions(), 2);
    assert!(
        fake.0
            .lock()
            .unwrap()
            .decisions
            .iter()
            .all(|facts| facts.install_id == install_id && facts.user_id == owner())
    );
    server.abort();
}

#[tokio::test]
async fn the_link_turns_every_caller_into_a_program_that_cannot_consent() {
    let (fake, _) = Fake::with_install(owner());
    let (url, server) = serve_link(&fake).await;
    let client = link_client(&url, LINK_KEY);
    let person = Caller {
        user_id: owner(),
        kind: CallerKind::Person,
        session_id: None,
    };
    let outcome = client
        .apply(
            &person,
            ApplyRequest {
                plan_id: Uuid::now_v7(),
                digest: "sha256:plan".to_owned(),
            },
        )
        .await
        .unwrap();
    assert!(matches!(outcome, ApplyOutcome::ConfirmationRequired { .. }));
    let state = fake.0.lock().unwrap();
    assert_eq!(state.profile_writes, 0);
    assert_eq!(state.callers.len(), 1);
    assert_eq!(state.callers[0].kind, CallerKind::Program);
    assert_eq!(state.callers[0].user_id, owner());
    drop(state);
    server.abort();
}

#[tokio::test]
async fn the_link_refuses_a_wrong_key_and_a_foreign_registration() {
    let (fake, _) = Fake::with_install(owner());
    let (url, server) = serve_link(&fake).await;

    // A wrong key reaches nothing; the turn gets no package tools and does not fail.
    let wrong = link_client(&url, "another-key");
    let error = wrong
        .search(&Caller::program(owner(), None), SearchQuery::default())
        .await
        .unwrap_err();
    assert_eq!(error.code, codes::HOST_UNAVAILABLE);
    assert!(
        PackageToolSource::new(wrong.clone(), wrong)
            .for_turn(owner(), None)
            .await
            .is_none()
    );
    assert!(fake.0.lock().unwrap().callers.is_empty());

    // Another account cannot run or decide on a registration listed for the owner.
    let client = link_client(&url, LINK_KEY);
    let registration = client
        .package_tools(&Caller::program(owner(), None))
        .await
        .unwrap()
        .remove(0);
    let input = json!({ "sessionId": "s-1" });
    let error = client
        .run_package_tool(
            &Caller::program(member(), None),
            PackageToolCall {
                registration: &registration,
                call_id: Uuid::now_v7(),
                input: &input,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, codes::FORBIDDEN);
    assert_eq!(fake.handler_runs(), 0);
    assert_eq!(fake.decisions(), 0);
    server.abort();
}

#[tokio::test]
async fn the_server_refusal_stops_a_run_the_client_was_told_to_run() {
    let (fake, install_id) = Fake::with_install(owner());
    let (url, server) = serve_link(&fake).await;
    let client = link_client(&url, LINK_KEY);
    let registration = client
        .package_tools(&Caller::program(owner(), None))
        .await
        .unwrap()
        .remove(0);
    // The package is turned off after the client decided.
    fake.disable(install_id);
    let input = json!({ "sessionId": "s-1" });
    let error = client
        .run_package_tool(
            &Caller::program(owner(), None),
            PackageToolCall {
                registration: &registration,
                call_id: Uuid::now_v7(),
                input: &input,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, codes::DEACTIVATED);
    assert_eq!(fake.handler_runs(), 0);
    server.abort();
}

#[tokio::test]
async fn an_unreachable_platform_leaves_the_turn_without_package_tools() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let client = link_client(&url, LINK_KEY);
    assert!(
        PackageToolSource::new(client.clone(), client.clone())
            .for_turn(owner(), None)
            .await
            .is_none()
    );
    let facts = PackageToolFacts {
        session_id: None,
        user_id: owner(),
        profile_id: Uuid::now_v7(),
        install_id: Uuid::now_v7(),
        contribution_id: TOOL.to_owned(),
        generation: 1,
        authority_epoch: 1,
        requires: Vec::new(),
        class: ToolClass::ReadOnly,
        tool_call_id: Uuid::now_v7(),
    };
    assert_eq!(
        client.decide(&facts).await,
        ToolDecision::Refuse {
            code: codes::HOST_UNAVAILABLE
        }
    );
}

#[tokio::test]
async fn link_forwards_surfaces_and_safe_mode_end_to_end() {
    let (fake, _) = Fake::with_install(owner());
    let (url, server) = serve_link(&fake).await;
    let client = link_client(&url, LINK_KEY);
    let link_context = ExtensionAgentToolContext::new(client).with_session(Some(Uuid::now_v7()));
    let toolset = management_toolset();

    let surfaces = toolset
        .try_tool_call(
            link_context.clone(),
            RequestContext::new(owner()),
            "ReadExtensionSurfaces",
            &json!({}),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        surfaces["catalog"]["sdkVersion"],
        extension_manifest::SDK_VERSION
    );
    assert_eq!(surfaces["catalog"]["slots"].as_array().unwrap().len(), 27);
    assert_eq!(
        surfaces["catalog"]["contributionKinds"]
            .as_array()
            .unwrap()
            .len(),
        20
    );
    assert_eq!(
        surfaces["slotHolders"]["chat-code-block"],
        format!("{PACKAGE}/code-block")
    );
    assert_eq!(surfaces["safeMode"], false);

    let entered = toolset
        .try_tool_call(
            link_context.clone(),
            RequestContext::new(owner()),
            "SetExtensionSafeMode",
            &json!({ "on": true }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(entered["status"], "on");
    assert_eq!(entered["reason"], "agent");

    let after_safe_mode = toolset
        .try_tool_call(
            link_context.clone(),
            RequestContext::new(owner()),
            "ReadExtensionSurfaces",
            &json!({}),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after_safe_mode["safeMode"], true);
    assert!(
        after_safe_mode["slotHolders"]
            .as_object()
            .unwrap()
            .is_empty()
    );

    let exit = toolset
        .try_tool_call(
            link_context,
            RequestContext::new(owner()),
            "SetExtensionSafeMode",
            &json!({ "on": false }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit["status"], "confirmation_required");

    server.abort();
}
