use std::sync::Arc;

use agent_session_core::routines::RoutineSessionError;
use ai_admission::bot_limit::{BotLimitError, BotLimitReached};
use axum::extract::{FromRef, Path, Query, State, rejection::JsonRejection};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use bots_core::models::{AgentMcpServer, BotId};
use bots_core::proposals::{
    BotChangeProposed, BotProposals, BotRoutinePriority, ProposeBotChangeRequest,
};
use chrono_tz::Tz;
use entity_access_core::ports::EntityAccessService;
use entity_access_inbound::axum_extractors::ScheduledActionAccessExtractor;
use entity_kind::EntityAppearance;
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use scheduled_action_core::block_reasons::{OwnerDecision, RoutinePreferences, RoutinePriority};
use scheduled_action_core::catalog::CatalogEntry;
use scheduled_action_core::code_check::CodeCheckError;
use scheduled_action_core::code_upgrade::CodeUpgrade;
use scheduled_action_core::confirmed_plan::{ConfirmRoutinePlan, RoutinePlan};
use scheduled_action_core::drafts::InvalidDraft;
use scheduled_action_core::drafts::jobs::DraftJobError;
use scheduled_action_core::dry_run::DryRunView;
use scheduled_action_core::event_trigger::ActionTrigger;
use scheduled_action_core::initiative::InitiativeError;
use scheduled_action_core::knob_entities::UnusableKnob;
use scheduled_action_core::models::{
    ActionConfiguration, ActionConfigurationUpdate, ActionExecutionRecord, ActionPolicyError,
    AlreadyRunningError, CreatedItem, CreatedRoutine, InProgressExecution, ListScope, ListedAction,
    ListedRun, OwnerNotUserError, Requester, RoutineAppsError, RoutineCheck, RunCaller, Schedule,
    ScheduledAction, SpawnSubRoutine, SubRoutineKey,
};
use scheduled_action_core::ports::{SavedAction, ScheduledActionService};
use scheduled_action_core::sponsorship::{
    ConfirmSponsorshipRequest, RevokeSponsorshipRequest, SponsorshipDenied, SponsorshipPauseReason,
    SponsorshipView,
};
use scheduled_action_core::target_validation::TargetValidationError;
use scheduled_action_core::task_plan::TaskPlanError;
use scheduled_action_core::templates::TemplateInputError;
use scheduled_action_core::usage::UsageRequestError;
use serde::{Deserialize, Serialize};
use shared_types::response::EmptyResponse;
use utoipa::{IntoParams, ToSchema};
use {
    ai_billing_core::AiAdmissionError, ai_billing_core::PlanTier,
    ai_billing_inbound::admission::AiAdmissionErrorBody,
};
use {
    entity_access_core::models::EditAccessLevel, entity_access_core::models::EntityAccessReceipt,
    entity_access_core::models::OwnerAccessLevel, entity_access_core::models::RequiredPermission,
    entity_access_core::models::ViewAccessLevel,
};
use {
    entity_registry_core::NonUserOwners, entity_registry_core::OwnedPurgeOutcome,
    entity_registry_inbound::CreationPrincipalExtractor,
};
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::InternalOnly, rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOnly,
    rox_authorization_inbound::UserOrInternal,
    rox_authorization_inbound::UserOrInternalAuthorization,
    rox_authorization_inbound::UserOrInternalCaller, rox_authorization_inbound::is_in_person,
    rox_authorization_inbound::is_program_run,
};

mod app_refusal;
pub(crate) mod flow;
#[cfg(test)]
pub(crate) mod test;
pub(crate) mod trials;

pub use app_refusal::{RoutineAppsCode, RoutineAppsErrorBody};

/// Canonical trigger plus deprecated cron fields for existing clients. Event
/// responses omit legacy fields rather than inventing a schedule or timezone.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScheduledActionResponse {
    #[serde(flatten)]
    pub action: ScheduledAction,
    /// Deprecated: use `trigger.schedule`. Present only for cron actions.
    #[deprecated(note = "use trigger.schedule")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub schedule: Option<Schedule>,
    /// Deprecated: use `trigger.timezone`. Present only for cron actions.
    #[deprecated(note = "use trigger.timezone")]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub timezone: Option<Tz>,
    /// The latest finished run, with what each step did. Present only in
    /// lists, and only once the routine has finished a run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_run: Option<ActionExecutionRecord>,
}

impl From<ScheduledAction> for ScheduledActionResponse {
    #[expect(deprecated, reason = "compatibility response populates legacy fields")]
    fn from(action: ScheduledAction) -> Self {
        let (schedule, timezone) = match &action.trigger {
            ActionTrigger::Cron { schedule, timezone } => (Some(schedule.clone()), Some(*timezone)),
            _ => (None, None),
        };
        Self {
            action,
            schedule,
            timezone,
            last_run: None,
        }
    }
}

impl From<ListedAction> for ScheduledActionResponse {
    fn from(listed: ListedAction) -> Self {
        Self {
            last_run: listed.last_run,
            ..Self::from(listed.action)
        }
    }
}

/// A routine to check, as the create body takes it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckRoutineRequest {
    pub routine: ActionConfiguration,
    /// What a routine draft's session created for the routine to use, such as
    /// the database it writes to; kept with its draft for the person to see.
    #[serde(default)]
    pub created: Vec<CreatedItem>,
    /// Apps a routine draft's session found the routine needs that its owner
    /// hasn't connected, for the person to connect before saving. The routine
    /// itself requires only connected ones.
    #[serde(default)]
    pub missing_apps: Vec<AgentMcpServer>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetScheduledActionEnabled {
    pub enabled: bool,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ListActionsQuery {
    /// Backend clients must opt in to event actions; defaults to false (cron-only).
    #[param(default = false)]
    pub include_events: Option<bool>,
    /// Also list active sub-routines, the routines other routines' runs
    /// created, without finished one-time ones; defaults to false (top-level
    /// routines only).
    #[param(default = false)]
    pub include_children: Option<bool>,
    /// List only this routine's sub-routines: the active ones and its newest
    /// 200 finished one-time ones.
    #[param(value_type = Option<String>, format = Uuid)]
    pub parent: Option<Uuid>,
}

/// A finished run, with the routines it created.
#[derive(Debug, Serialize, ToSchema)]
pub struct ExecutionRecordResponse {
    #[serde(flatten)]
    pub record: ActionExecutionRecord,
    /// The sub-routines this run created, or last spawned from a definition
    /// under their key, that still follow the routine.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub created: Vec<CreatedRoutine>,
}

impl From<ListedRun> for ExecutionRecordResponse {
    fn from(run: ListedRun) -> Self {
        Self {
            record: run.record,
            created: run.created,
        }
    }
}

pub struct ScheduledActionRouterState<S, Svc, Auth> {
    pub service: Arc<S>,
    pub access_service: Arc<Svc>,
    pub authorization_state: RoxAuthorizationState<Auth>,
    /// Where a program's change to a personal bot's routine waits for the
    /// bot's owner. Without it the change is only refused.
    pub proposals: Option<Arc<dyn BotProposals>>,
}

impl<S, Svc, Auth> Clone for ScheduledActionRouterState<S, Svc, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            access_service: Arc::clone(&self.access_service),
            authorization_state: self.authorization_state.clone(),
            proposals: self.proposals.clone(),
        }
    }
}

/// A personal bot's routine a program asks to change, and who asks.
struct ProgramsRoutine {
    owner: RoxUserIdStr<'static>,
    bot_id: BotId,
    routine_id: Uuid,
    proposed_by: Option<BotId>,
}

impl<S: ScheduledActionService, Svc, Auth> ScheduledActionRouterState<S, Svc, Auth> {
    /// The routine as a proposal needs it, when a program asks and it belongs
    /// to a personal bot.
    async fn programs_routine<T: RequiredPermission>(
        &self,
        receipt: &EntityAccessReceipt<T>,
        caller: RunCaller,
        user: Option<&UserOrInternalAuthorization>,
    ) -> Result<Option<ProgramsRoutine>, ScheduledActionApiError> {
        if self.proposals.is_none() || caller.requester == Requester::Person {
            return Ok(None);
        }
        let routine = self.service.get_action(receipt).await?;
        let (Some(bot), Some(routine_id)) = (&routine.bot, routine.id) else {
            return Ok(None);
        };
        Ok(Some(ProgramsRoutine {
            owner: routine.owner_user().map_err(anyhow::Error::from)?.clone(),
            bot_id: bot.bot_id,
            routine_id,
            proposed_by: caller.agent.or(user.and_then(|user| user.user.agent_id)),
        }))
    }

    /// Leave a refused change to the bot's owner. When it cannot be proposed,
    /// the program gets the refusal itself.
    async fn propose(
        &self,
        routine: Option<ProgramsRoutine>,
        refusal: anyhow::Error,
        change: impl FnOnce(OwnerDecision, Uuid) -> Option<ProposeBotChangeRequest>,
    ) -> ScheduledActionApiError {
        let decision = match refusal.downcast_ref::<ActionPolicyError>() {
            Some(ActionPolicyError::NeedsOwner(decision)) => *decision,
            _ => return refusal.into(),
        };
        let (Some(proposals), Some(routine)) = (&self.proposals, routine) else {
            return refusal.into();
        };
        let Some(change) = change(decision, routine.routine_id) else {
            return refusal.into();
        };
        let proposed = proposals
            .propose(routine.owner, routine.proposed_by, routine.bot_id, change)
            .await;
        match proposed {
            Ok(proposal) => ScheduledActionApiError::Proposed(Box::new(proposal.into())),
            Err(error) => {
                tracing::warn!(?error, "could not propose a change to a bot's routine");
                refusal.into()
            }
        }
    }
}

impl<S, Svc, Auth> FromRef<ScheduledActionRouterState<S, Svc, Auth>> for Arc<Svc> {
    fn from_ref(state: &ScheduledActionRouterState<S, Svc, Auth>) -> Self {
        Arc::clone(&state.access_service)
    }
}

impl<S, Svc, Auth> FromRef<ScheduledActionRouterState<S, Svc, Auth>>
    for RoxAuthorizationState<Auth>
{
    fn from_ref(state: &ScheduledActionRouterState<S, Svc, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Team bots reach the domain so a non-user owner is `OwnerNotUserError`.
///
/// `NonUserOwners::Disabled` would reject that caller with a generic 403
/// before the service could return the explicit message.
impl<S, Svc, Auth> FromRef<ScheduledActionRouterState<S, Svc, Auth>> for NonUserOwners {
    fn from_ref(_state: &ScheduledActionRouterState<S, Svc, Auth>) -> Self {
        NonUserOwners::Enabled
    }
}

pub fn scheduled_action_router<S, Svc, Auth, St>(
    state: ScheduledActionRouterState<S, Svc, Auth>,
) -> Router<St>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    St: Send + Sync,
{
    Router::new()
        .route(
            "/scheduled-actions/user/{user_id}",
            delete(delete_user_actions::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/internal/{id}",
            delete(purge_owned_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions",
            get(list_actions::<S, Svc, Auth>).post(create_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}",
            get(get_action::<S, Svc, Auth>)
                .put(update_action::<S, Svc, Auth>)
                .delete(delete_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/flow",
            get(flow::get_flow::<S, Svc, Auth>).put(flow::set_flow_layout::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/flow/program",
            put(flow::reorder_flow::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/appearance",
            put(set_appearance::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/enabled",
            put(set_action_enabled::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/preferences",
            put(set_action_preferences::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/detach",
            post(detach_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/execute",
            post(execute_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/plan",
            get(get_routine_plan::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/plan/execute",
            post(execute_routine_plan::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/trials",
            get(trials::get_trial::<S, Svc, Auth>).post(trials::start_trial::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/trials/stop",
            post(trials::stop_trial::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/dry-run",
            get(get_dry_run::<S, Svc, Auth>).post(start_dry_run::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/stop",
            post(stop_run::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/history",
            get(list_history::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/code-upgrades",
            get(list_code_upgrades::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/unusable-items",
            get(list_unusable_items::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/check",
            post(check_action::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/spawn",
            post(spawn_sub_routine::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/sponsorship",
            get(get_sponsorship::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/sponsorship/confirm",
            post(confirm_sponsorship::<S, Svc, Auth>),
        )
        .route(
            "/scheduled-actions/{id}/sponsorship/revoke",
            post(revoke_sponsorship::<S, Svc, Auth>),
        )
        .route("/scheduled-actions/catalog", get(catalog::<S, Svc, Auth>))
        .with_state(state)
}

async fn delete_user_actions<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    _internal: RoxAuthorizationExtractor<Auth, InternalOnly>,
    Path(user_id): Path<RoxUserIdStr<'static>>,
) -> Result<StatusCode, ScheduledActionApiError>
where
    S: ScheduledActionService,
    Auth: RoxAuthorizationService,
{
    state.service.delete_user_actions(user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct OwnerQuery {
    owner: Owner,
}

/// Internal owner removal: never grants delete authority to a user or bot
/// token. 204 once the action is gone, including when it already was. 409
/// when another owner holds it, and nothing was deleted. 500 when the delete
/// failed; the purge converges, so the caller retries.
#[tracing::instrument(skip_all, fields(%id, owner.kind = ?owner.owner_type()))]
async fn purge_owned_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    _internal: RoxAuthorizationExtractor<Auth, InternalOnly>,
    Path(id): Path<Uuid>,
    Query(OwnerQuery { owner }): Query<OwnerQuery>,
) -> StatusCode
where
    S: ScheduledActionService,
    Auth: RoxAuthorizationService,
{
    match state.service.purge_owned_action(id, &owner).await {
        Ok(OwnedPurgeOutcome::Purged) => StatusCode::NO_CONTENT,
        Ok(OwnedPurgeOutcome::OwnedElsewhere) => StatusCode::CONFLICT,
        Err(error) => {
            tracing::error!(error = ?error, "unable to purge the owned scheduled action");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "scheduled actions",
    operation_id = "scheduled_action_health",
    responses(
        (status = 200, description = "health", body = EmptyResponse),
    )
)]
pub async fn health() -> impl IntoResponse {
    Json(EmptyResponse::default())
}

/// Where a new routine came from.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CreateActionQuery {
    /// The routine suggestion it is saved from, recorded on the routine.
    #[param(value_type = Option<String>, format = Uuid)]
    pub suggestion_id: Option<Uuid>,
    /// A name for a routine a routine's run creates: the same key under the
    /// same parent updates that sub-routine instead of adding another.
    /// Rejected outside a routine's run.
    pub key: Option<String>,
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/check",
    tag = "scheduled actions",
    operation_id = "check_scheduled_action",
    request_body = CheckRoutineRequest,
    responses(
        (status = 200, body = RoutineCheck),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 500, body = String),
        (status = 503, body = String),
    )
)]
/// What saving this routine would find wrong, without saving it: the same
/// checks as creating it. A routine draft's session hands its draft back
/// this way.
pub async fn check_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    CreationPrincipalExtractor { principal, .. }: CreationPrincipalExtractor<Auth>,
    body: Result<Json<CheckRoutineRequest>, JsonRejection>,
) -> Result<Json<RoutineCheck>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(CheckRoutineRequest {
        routine,
        created,
        missing_apps,
    }) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    // The code-mode invocation the credential names, already validated
    // against its session at the router's boundary.
    let correlation = agent_attribution::context::current();
    Ok(Json(
        state
            .service
            .check_action(&principal, routine, created, missing_apps, correlation)
            .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions",
    tag = "scheduled actions",
    operation_id = "create_scheduled_action",
    params(CreateActionQuery),
    request_body = ActionConfiguration,
    responses(
        (status = 201, body = ScheduledActionResponse),
        (status = 200, body = ScheduledActionResponse, description = "The sub-routine its key already named, updated"),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 402, body = RoutineLimitErrorBody, description = "The owner's plan allows no more active routines"),
        (status = 403, body = String),
        (status = 409, body = String, description = "The routine already has the most active sub-routines it can"),
        (status = 500, body = String),
    )
)]
/// Create a routine. A create made by a routine's run, from its code step
/// or its Ask AI step's session, makes that routine's sub-routine: the
/// caller's credential says so, never the body.
pub async fn create_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    CreationPrincipalExtractor { principal, .. }: CreationPrincipalExtractor<Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    Query(query): Query<CreateActionQuery>,
    body: Result<Json<ActionConfiguration>, JsonRejection>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let created = match query.suggestion_id {
        Some(suggestion_id) => {
            state
                .service
                .create_action_from_suggestion(
                    &principal,
                    req,
                    suggestion_id,
                    caller(user.as_ref().ok().map(|user| &user.authorization), &headers),
                )
                .await?
        }
        None => {
            let caller = caller(user.as_ref().ok().map(|user| &user.authorization), &headers);
            let key = query
                .key
                .as_deref()
                .map(SubRoutineKey::new)
                .transpose()
                .map_err(anyhow::Error::from)?;
            let saved = state
                .service
                .create_action_from(&principal, req, caller, key)
                .await?;
            let status = match saved {
                SavedAction::Created(_) => StatusCode::CREATED,
                SavedAction::Updated(_) => StatusCode::OK,
            };
            return Ok((
                status,
                Json(ScheduledActionResponse::from(saved.into_action())),
            ));
        }
    };
    Ok((
        StatusCode::CREATED,
        Json(ScheduledActionResponse::from(created)),
    ))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/spawn",
    tag = "scheduled actions",
    operation_id = "spawn_sub_routine",
    request_body = SpawnSubRoutine,
    responses(
        (status = 201, body = ScheduledActionResponse),
        (status = 200, body = ScheduledActionResponse, description = "The sub-routine its key already named, updated"),
        (status = 400, body = String, description = "Not from a routine's run, no such sub-routine, or inputs that don't fit it"),
        (status = 401, body = String),
        (status = 402, body = RoutineLimitErrorBody, description = "The owner's plan allows no more active routines"),
        (status = 403, body = String),
        (status = 409, body = String, description = "The routine already has the most active sub-routines it can"),
        (status = 500, body = String),
    )
)]
/// Spawn one of the sub-routines the running routine defines. Only a
/// routine's run may, proven by its credential as a create is; the new
/// routine is that routine's sub-routine.
pub async fn spawn_sub_routine<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    CreationPrincipalExtractor { principal, .. }: CreationPrincipalExtractor<Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    body: Result<Json<SpawnSubRoutine>, JsonRejection>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let caller = caller(user.as_ref().ok().map(|user| &user.authorization), &headers);
    let saved = state
        .service
        .spawn_sub_routine(&principal, req, caller)
        .await?;
    let status = match saved {
        SavedAction::Created(_) => StatusCode::CREATED,
        SavedAction::Updated(_) => StatusCode::OK,
    };
    Ok((
        status,
        Json(ScheduledActionResponse::from(saved.into_action())),
    ))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions",
    tag = "scheduled actions",
    operation_id = "list_scheduled_actions",
    params(ListActionsQuery),
    responses(
        (status = 200, body = Vec<ScheduledActionResponse>),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 500, body = String),
    )
)]
pub async fn list_actions<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<ListActionsQuery>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Auth: RoxAuthorizationService,
{
    let actions = state
        .service
        .get_actions(
            user.authorization.user.rox_user_id.clone(),
            query.include_events.unwrap_or(false),
            match (query.parent, query.include_children.unwrap_or(false)) {
                (Some(parent), _) => ListScope::ChildrenOf(parent),
                (None, true) => ListScope::WithChildren,
                (None, false) => ListScope::TopLevel,
            },
        )
        .await?;
    Ok(Json(
        actions
            .into_iter()
            .map(ScheduledActionResponse::from)
            .collect::<Vec<_>>(),
    ))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn get_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
) -> Result<Json<ScheduledActionResponse>, ScheduledActionApiError>
where
    S: ScheduledActionService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let action = state.service.get_action(&entity_access_receipt).await?;
    Ok(Json(action.into()))
}

/// An older client may omit the version. A current editor sends the revision
/// from which its draft was made, even if the server has since changed it.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ActionWriteQuery {
    pub expected_revision: Option<i64>,
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}",
    tag = "scheduled actions",
    operation_id = "update_scheduled_action",
    params(("id" = String, Path, description = "ID of the scheduled action"), ActionWriteQuery),
    request_body = ActionConfigurationUpdate,
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 400, body = String),
        (status = 402, body = RoutineLimitErrorBody, description = "The owner's plan allows no more active routines"),
        (status = 409, body = String, description = "Configuration changed or execution is active"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn update_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<EditAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    Query(query): Query<ActionWriteQuery>,
    body: Result<Json<ActionConfigurationUpdate>, JsonRejection>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let updated = state
        .service
        .update_action_at_revision(
            entity_access_receipt,
            req,
            caller(user.as_ref().ok().map(|user| &user.authorization), &headers),
            query.expected_revision,
        )
        .await?;
    Ok(Json(ScheduledActionResponse::from(updated)))
}

/// Who sends the request, from its verified credential: a person or a
/// program, the routine a code step's token is signed for, the code-mode
/// invocation of an agent session, and the agent an internal service names.
/// Only an internal service's word for the agent is taken.
pub(crate) fn caller(
    user: Option<&UserOrInternalAuthorization>,
    headers: &axum::http::HeaderMap,
) -> RunCaller {
    let internal = user.is_some_and(|user| matches!(user.caller, UserOrInternalCaller::Internal));
    let agent = headers
        .get(routine_program::ACTING_AGENT_HEADER)
        .filter(|_| internal)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .map(BotId::new_from_uuid);
    RunCaller {
        routine: agent_attribution::context::current_routine(),
        correlation: agent_attribution::context::current(),
        agent,
        requester: requester(user, headers),
    }
}

/// A person in the app ([`is_in_person`]), an account manager holding a
/// credential for their account, another credential of theirs that names no
/// program, or a program acting for them: an agent's or a routine's run
/// (signed claims or the code-execution mark), a bot, or an internal service.
/// The service tells a person and their other credential apart only for what
/// runs a personal bot.
pub(crate) fn requester(
    user: Option<&UserOrInternalAuthorization>,
    headers: &axum::http::HeaderMap,
) -> Requester {
    match user {
        Some(user) if is_in_person(&user.user, headers) => Requester::Person,
        Some(user) if user.user.account_manager().is_some() => Requester::AccountManager,
        Some(user)
            if matches!(user.caller, UserOrInternalCaller::User)
                && !is_program_run(user.user.attribution(), headers) =>
        {
            Requester::Credential
        }
        Some(_) | None => Requester::Program,
    }
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}/appearance",
    tag = "scheduled actions",
    operation_id = "set_scheduled_action_appearance",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    request_body = EntityAppearance,
    responses((status = 200, body = EntityAppearance), (status = 400), (status = 401), (status = 404)),
)]
pub async fn set_appearance<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    body: Result<Json<EntityAppearance>, JsonRejection>,
) -> Result<Json<EntityAppearance>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(appearance) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    Ok(Json(
        state
            .service
            .set_appearance(entity_access_receipt, appearance)
            .await?,
    ))
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}/enabled",
    tag = "scheduled actions",
    operation_id = "set_scheduled_action_enabled",
    params(("id" = String, Path, description = "ID of the scheduled action"), ActionWriteQuery),
    request_body = SetScheduledActionEnabled,
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 400, body = String),
        (status = 402, body = RoutineLimitErrorBody, description = "The owner's plan allows no more active routines"),
        (status = 403, body = BotChangeProposed, description = "A program asked to switch a personal bot's routine on: nothing changed, and the change waits for the bot's owner"),
        (status = 409, body = String, description = "Configuration changed or execution is active"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn set_action_enabled<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<EditAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    Query(query): Query<ActionWriteQuery>,
    body: Result<Json<SetScheduledActionEnabled>, JsonRejection>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let user = user.as_ref().ok().map(|user| &user.authorization);
    let caller = caller(user, &headers);
    let routine = state
        .programs_routine(&entity_access_receipt, caller, user)
        .await?;
    let set = state
        .service
        .set_enabled_at_revision(
            entity_access_receipt,
            req.enabled,
            caller,
            query.expected_revision,
        )
        .await;
    match set {
        Ok(action) => Ok(Json(ScheduledActionResponse::from(action))),
        Err(refusal) => Err(state
            .propose(routine, refusal, |decision, routine_id| {
                matches!(
                    decision,
                    OwnerDecision::EnableRoutine | OwnerDecision::ResumeRoutine
                )
                .then_some(ProposeBotChangeRequest::EnableRoutine { routine_id })
            })
            .await),
    }
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}/preferences",
    tag = "scheduled actions",
    operation_id = "set_scheduled_action_preferences",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    request_body = RoutinePreferences,
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 400, body = String, description = "Not a personal bot's routine"),
        (status = 401, body = String),
        (status = 403, body = BotChangeProposed, description = "A program asked for another priority: nothing changed, and the change waits for the bot's owner"),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
/// Change the priority and notifications of a personal bot's routine; absent
/// fields stay as they are.
pub async fn set_action_preferences<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    body: Result<Json<RoutinePreferences>, JsonRejection>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let user = user.as_ref().ok().map(|user| &user.authorization);
    let caller = caller(user, &headers);
    let routine = state
        .programs_routine(&entity_access_receipt, caller, user)
        .await?;
    let set = state
        .service
        .set_preferences(entity_access_receipt, req, caller)
        .await;
    match set {
        Ok(action) => Ok(Json(ScheduledActionResponse::from(action))),
        // A proposal carries a priority alone, so one that would leave out
        // the rest of what was asked is not made.
        Err(refusal) => Err(state
            .propose(routine, refusal, |_, routine_id| {
                let priority = req.priority.filter(|_| req.quiet.is_none())?;
                Some(ProposeBotChangeRequest::SetRoutinePriority {
                    routine_id,
                    priority: match priority {
                        RoutinePriority::Normal => BotRoutinePriority::Normal,
                        RoutinePriority::Important => BotRoutinePriority::Important,
                    },
                })
            })
            .await),
    }
}

#[utoipa::path(
    delete,
    path = "/scheduled-actions/{id}",
    tag = "scheduled actions",
    operation_id = "delete_scheduled_action",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 204),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn delete_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    state.service.delete_action(entity_access_receipt).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/detach",
    tag = "scheduled actions",
    operation_id = "detach_scheduled_action",
    params(("id" = String, Path, description = "ID of the sub-routine")),
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 400, body = String, description = "Not a sub-routine"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
/// Keep a sub-routine as the owner's own routine: it moves to the main list
/// and no longer follows the routine whose run created it.
pub async fn detach_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<EditAccessLevel, Svc, Auth>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let action = state.service.detach_action(entity_access_receipt).await?;
    Ok(Json(ScheduledActionResponse::from(action)))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/execute",
    tag = "scheduled actions",
    operation_id = "execute_scheduled_action_now",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = InProgressExecution),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String, description = "It runs a personal bot, and an API key asked"),
        (status = 404, body = String),
        (status = 409, body = String, description = "Action is already running, or something blocks it"),
        (status = 402, body = AiAdmissionErrorBody, description = "AI allowance exhausted, or the daily limit for the owner's bots"),
        (status = 422, body = RoutineAppsErrorBody, description = "The routine's apps aren't all connected, or its agent can't use apps"),
        (status = 503, body = AiAdmissionErrorBody, description = "AI usage validation unavailable; retry later"),
        (status = 500, body = String),
    )
)]
pub async fn execute_action<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let execution = state
        .service
        .execute_action_now(
            entity_access_receipt,
            caller(user.as_ref().ok().map(|user| &user.authorization), &headers),
        )
        .await?;
    Ok(Json(execution))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/plan",
    tag = "scheduled actions",
    operation_id = "get_routine_plan",
    params(("id" = String, Path, description = "ID of a routine of one code step and one Ask AI step that is off")),
    responses(
        (status = 200, body = RoutinePlan),
        (status = 400, body = String, description = "Not one code step followed by one Ask AI step"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 409, body = String, description = "The routine is on, so it also starts by itself"),
        (status = 500, body = String),
    )
)]
/// What the routine would do if its owner confirmed it now, with the version
/// and confirmation id to confirm. Starts and stores nothing.
pub async fn get_routine_plan<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
) -> Result<Json<RoutinePlan>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(state.service.get_plan(entity_access_receipt).await?))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/plan/execute",
    tag = "scheduled actions",
    operation_id = "execute_routine_plan",
    params(("id" = String, Path, description = "ID of the routine whose plan was shown")),
    request_body = ConfirmRoutinePlan,
    responses(
        (status = 200, body = InProgressExecution),
        (status = 400, body = String, description = "Not one code step followed by one Ask AI step"),
        (status = 401, body = String),
        (status = 403, body = String, description = "An API key or a program asked: only the owner themselves can confirm"),
        (status = 404, body = String),
        (status = 409, body = String, description = "The routine changed or is on, it is running, or this confirmation already started a run"),
        (status = 402, body = AiAdmissionErrorBody, description = "AI allowance exhausted"),
        (status = 422, body = RoutineAppsErrorBody, description = "The routine's apps aren't all connected, or its agent can't use apps"),
        (status = 503, body = AiAdmissionErrorBody, description = "AI usage validation unavailable; retry later"),
        (status = 500, body = String),
    )
)]
/// Run the plan the owner confirmed now, once per confirmation. The run is in
/// the routine's history like any other started by hand.
pub async fn execute_routine_plan<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    Json(confirmed): Json<ConfirmRoutinePlan>,
) -> Result<Json<InProgressExecution>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let caller = caller(user.as_ref().ok().map(|user| &user.authorization), &headers);
    let started = state
        .service
        .execute_plan(entity_access_receipt, confirmed, caller)
        .await?;
    Ok(Json(started))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/dry-run",
    tag = "scheduled actions",
    operation_id = "start_scheduled_action_dry_run",
    params(("id" = String, Path, description = "ID of a personal bot's routine")),
    responses(
        (status = 200, body = InProgressExecution),
        (status = 400, body = String, description = "Not a personal bot's routine"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 409, body = String, description = "It is already running, or something other than not being tried out stops it"),
        (status = 402, body = AiAdmissionErrorBody, description = "The daily limit for the owner's bots is used up"),
        (status = 422, body = RoutineAppsErrorBody, description = "The routine's apps aren't all connected"),
        (status = 503, body = AiAdmissionErrorBody, description = "The daily limit can't be read; retry later"),
        (status = 500, body = String),
    )
)]
/// Try a personal bot's routine out now: it does its work, and whatever it
/// would send or change outside is only drafted. One its owner starts lets
/// them switch the routine on; one a program starts doesn't.
pub async fn start_dry_run<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
) -> Result<Json<InProgressExecution>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let caller = caller(user.as_ref().ok().map(|user| &user.authorization), &headers);
    Ok(Json(
        state
            .service
            .execute_dry_run(entity_access_receipt, caller)
            .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/dry-run",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action_dry_run",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = Option<DryRunView>, description = "The routine's latest trial, in progress or over, with what it drafted; null when it has none"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn get_dry_run<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
) -> Result<Json<Option<DryRunView>>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state.service.latest_dry_run(entity_access_receipt).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/stop",
    tag = "scheduled actions",
    operation_id = "stop_scheduled_action_run",
    description = "Stop the routine's run in progress. It ends as stopped shortly after; with no run in progress, nothing changes.",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 204, description = "The stop was sent, or nothing was running"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn stop_run<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
) -> Result<StatusCode, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    state.service.stop_run(entity_access_receipt).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/history",
    tag = "scheduled actions",
    operation_id = "list_scheduled_action_history",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = Vec<ExecutionRecordResponse>),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn list_history<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let records = state
        .service
        .get_execution_records(entity_access_receipt)
        .await?;
    Ok(Json(
        records
            .into_iter()
            .map(ExecutionRecordResponse::from)
            .collect::<Vec<_>>(),
    ))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/code-upgrades",
    tag = "scheduled actions",
    operation_id = "list_scheduled_action_code_upgrades",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = Vec<CodeUpgrade>, description = "How the routine's code steps were brought to new SDKs, newest first"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn list_code_upgrades<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let upgrades = state
        .service
        .get_code_upgrades(entity_access_receipt)
        .await?;
    Ok(Json(upgrades))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/unusable-items",
    tag = "scheduled actions",
    operation_id = "list_scheduled_action_unusable_items",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = Vec<UnusableKnob>, description = "The routine's entity knobs whose item its owner can't use now: deleted, trashed, out of their reach, or not picked"),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn list_unusable_items<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
) -> Result<impl IntoResponse, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let knobs = state
        .service
        .get_unusable_knobs(entity_access_receipt)
        .await?;
    Ok(Json(knobs))
}

/// Which zone the catalog's schedules are written in.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CatalogQuery {
    /// IANA time zone, e.g. `America/New_York`.
    #[param(value_type = String)]
    pub timezone: Tz,
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/sponsorship",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action_sponsorship",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    responses(
        (status = 200, body = SponsorshipView),
        (status = 401, body = String),
        (status = 403, body = String, description = "Only the responsible owner in their own session may view payment sponsorship"),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn get_sponsorship<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
) -> Result<Json<SponsorshipView>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let view = state
        .service
        .view_sponsorship(
            entity_access_receipt,
            requester(user.as_ref().ok().map(|user| &user.authorization), &headers),
        )
        .await?;
    Ok(Json(view))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/sponsorship/confirm",
    tag = "scheduled actions",
    operation_id = "confirm_scheduled_action_sponsorship",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    request_body = ConfirmSponsorshipRequest,
    responses(
        (status = 200, body = SponsorshipView),
        (status = 400, body = String, description = "Invalid ceiling or term"),
        (status = 401, body = String),
        (status = 402, body = SponsorshipErrorBody, description = "Responsible payer is unavailable"),
        (status = 403, body = String, description = "Only the responsible owner in their own session may confirm payment sponsorship"),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn confirm_sponsorship<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    body: Result<Json<ConfirmSponsorshipRequest>, JsonRejection>,
) -> Result<Json<SponsorshipView>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(req) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let view = state
        .service
        .confirm_sponsorship(
            entity_access_receipt,
            requester(user.as_ref().ok().map(|user| &user.authorization), &headers),
            req,
        )
        .await?;
    Ok(Json(view))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/sponsorship/revoke",
    tag = "scheduled actions",
    operation_id = "revoke_scheduled_action_sponsorship",
    params(("id" = String, Path, description = "ID of the scheduled action")),
    request_body = Option<RevokeSponsorshipRequest>,
    responses(
        (status = 200, body = SponsorshipView),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String, description = "Only the responsible owner in their own session may revoke payment sponsorship"),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
pub async fn revoke_sponsorship<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: Result<
        RoxAuthorizationExtractor<Auth, UserOrInternal>,
        rox_authorization_inbound::RoxAuthorizationRejection,
    >,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<SponsorshipView>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let req = if body.is_empty() {
        RevokeSponsorshipRequest::default()
    } else {
        serde_json::from_slice::<Option<RevokeSponsorshipRequest>>(&body)
            .map_err(|error| ScheduledActionApiError::InvalidBody(error.to_string()))?
            .unwrap_or_default()
    };
    let view = state
        .service
        .revoke_sponsorship(
            entity_access_receipt,
            requester(user.as_ref().ok().map(|user| &user.authorization), &headers),
            req,
        )
        .await?;
    Ok(Json(view))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/catalog",
    tag = "scheduled actions",
    operation_id = "routine_catalog",
    params(CatalogQuery),
    responses(
        (status = 200, body = Vec<CatalogEntry>, description = "Macro's routines, with schedules in the given zone; code steps only where code can be saved"),
        (status = 400, body = String, description = "Not a time zone"),
        (status = 401, body = String),
    )
)]
pub async fn catalog<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    _user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Query(query): Query<CatalogQuery>,
) -> Json<Vec<CatalogEntry>>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Json(state.service.catalog(query.timezone))
}

pub enum ScheduledActionApiError {
    InvalidRequest(JsonRejection),
    InvalidBody(String),
    /// A program asked for what only a person may do.
    OnlyOwner(&'static str),
    /// A program's change to a personal bot's routine waits for its owner.
    Proposed(Box<BotChangeProposed>),
    Service(anyhow::Error),
}

impl From<anyhow::Error> for ScheduledActionApiError {
    fn from(err: anyhow::Error) -> Self {
        Self::Service(err)
    }
}

/// A write that would activate more routines than the owner's plan allows.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RoutineLimitErrorBody {
    /// Human-readable explanation.
    pub error: String,
    pub code: RoutineLimitCode,
    /// How many routines the plan allows to be active at once.
    pub limit: u32,
    /// The plan the limit comes from.
    pub plan: PlanTier,
}

/// Stable code clients match on, distinct from AI allowance codes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoutineLimitCode {
    RoutineLimitReached,
}

/// Paid scheduled run or activation blocked due to missing, changed, or revoked sponsorship.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SponsorshipErrorBody {
    /// Human-readable explanation.
    pub error: String,
    /// Structured reason paid execution is paused.
    pub reason: SponsorshipPauseReason,
}

impl IntoResponse for ScheduledActionApiError {
    fn into_response(self) -> axum::response::Response {
        let error = match self {
            Self::InvalidRequest(rejection) => {
                let status = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    StatusCode::PAYLOAD_TOO_LARGE
                } else {
                    StatusCode::BAD_REQUEST
                };
                // The caller's own input, naming the field it rejected.
                return (status, rejection.body_text()).into_response();
            }
            Self::InvalidBody(message) => {
                return (StatusCode::BAD_REQUEST, message).into_response();
            }
            Self::OnlyOwner(message) => {
                return (StatusCode::FORBIDDEN, message).into_response();
            }
            Self::Proposed(proposed) => {
                return (StatusCode::FORBIDDEN, Json(proposed)).into_response();
            }
            Self::Service(error) => error,
        };
        if let Some(conflict) = error.downcast_ref::<scheduled_action_core::flow::FlowConflict>() {
            return (StatusCode::CONFLICT, Json(conflict)).into_response();
        }
        if let Some(invalid) = error.downcast_ref::<scheduled_action_core::flow::InvalidFlow>() {
            return (StatusCode::BAD_REQUEST, invalid.to_string()).into_response();
        }
        if let Some(admission) = error.downcast_ref::<AiAdmissionError>() {
            return (*admission).into_response();
        }
        if let Some(reached) = error.downcast_ref::<BotLimitReached>() {
            return (
                StatusCode::PAYMENT_REQUIRED,
                Json(AiAdmissionErrorBody {
                    error: reached.to_string(),
                    code: reached.code().to_owned(),
                }),
            )
                .into_response();
        }
        if let Some(limit) = error.downcast_ref::<BotLimitError>() {
            let status = match limit {
                BotLimitError::UnknownBot => StatusCode::NOT_FOUND,
                BotLimitError::InvalidAmount => StatusCode::BAD_REQUEST,
                BotLimitError::Internal(_) => {
                    tracing::error!(error = ?limit, "bot limit unavailable");
                    let message = "The daily limit for your bots can't be read right now.";
                    return (StatusCode::SERVICE_UNAVAILABLE, message).into_response();
                }
            };
            return (status, limit.to_string()).into_response();
        }
        if let Some(refused) = error.downcast_ref::<InitiativeError>() {
            let status = match refused {
                InitiativeError::OnlyOwner => StatusCode::FORBIDDEN,
                InitiativeError::UnknownBot => StatusCode::NOT_FOUND,
            };
            return (status, refused.to_string()).into_response();
        }
        if let Some(denied) = error.downcast_ref::<SponsorshipDenied>() {
            return (
                StatusCode::PAYMENT_REQUIRED,
                Json(SponsorshipErrorBody {
                    error: denied.to_string(),
                    reason: denied.reason,
                }),
            )
                .into_response();
        }
        if let Some(policy) = error.downcast_ref::<ActionPolicyError>() {
            let status = match policy {
                ActionPolicyError::RoutineLimitReached(limit) => {
                    return (
                        StatusCode::PAYMENT_REQUIRED,
                        Json(RoutineLimitErrorBody {
                            error: policy.to_string(),
                            code: RoutineLimitCode::RoutineLimitReached,
                            limit: limit.max_active(),
                            plan: limit.plan(),
                        }),
                    )
                        .into_response();
                }
                ActionPolicyError::SponsorshipPaused(reason) => {
                    return (
                        StatusCode::PAYMENT_REQUIRED,
                        Json(SponsorshipErrorBody {
                            error: policy.to_string(),
                            reason: *reason,
                        }),
                    )
                        .into_response();
                }
                ActionPolicyError::NotFound => StatusCode::NOT_FOUND,
                ActionPolicyError::UpdateConflict
                | ActionPolicyError::TooManySubRoutines
                | ActionPolicyError::UnreviewedRewrite
                | ActionPolicyError::Blocked(_)
                | ActionPolicyError::NotTriedOut
                | ActionPolicyError::PlanOfActiveRoutine
                | ActionPolicyError::PlanChanged
                | ActionPolicyError::PlanAlreadyRan => StatusCode::CONFLICT,
                ActionPolicyError::NotSuggesting
                | ActionPolicyError::NeedsOwner(_)
                | ActionPolicyError::OwnerIdentityNeedsPerson
                | ActionPolicyError::OwnerIdentityNeedsAccountHolder
                | ActionPolicyError::SponsorshipSessionRequired => StatusCode::FORBIDDEN,
                ActionPolicyError::NoFutureFirings
                | ActionPolicyError::EventManagementDisabled
                | ActionPolicyError::EmailLabelsDisabled
                | ActionPolicyError::TaskDatesDisabled
                | ActionPolicyError::SubRoutinesDisabled
                | ActionPolicyError::ConditionsDisabled
                | ActionPolicyError::InvalidAppearance(_)
                | ActionPolicyError::GithubNotLinked
                | ActionPolicyError::UnknownInboxes
                | ActionPolicyError::DescriptionTooLong
                | ActionPolicyError::KeyOutsideRun
                | ActionPolicyError::SpawnOutsideRun
                | ActionPolicyError::Spawn(_)
                | ActionPolicyError::InvalidSubRoutine { .. }
                | ActionPolicyError::InvalidKey
                | ActionPolicyError::NotSubRoutine
                | ActionPolicyError::NulCharacter(_)
                | ActionPolicyError::BotRoutineOnlyAsksBot
                | ActionPolicyError::BotModelIsRoxs
                | ActionPolicyError::BelongsToOtherBot
                | ActionPolicyError::NotBotRoutine
                | ActionPolicyError::PlanUnsupported
                | ActionPolicyError::InvalidSponsorshipTerms(_) => StatusCode::BAD_REQUEST,
            };
            return (status, policy.for_caller()).into_response();
        }
        if let Some(usage) = error.downcast_ref::<UsageRequestError>() {
            return (StatusCode::BAD_REQUEST, usage.to_string()).into_response();
        }
        if let Some(draft) = error.downcast_ref::<InvalidDraft>() {
            return (StatusCode::BAD_REQUEST, draft.to_string()).into_response();
        }
        if let Some(plan) = error.downcast_ref::<TaskPlanError>() {
            let status = match plan {
                TaskPlanError::InvalidTask(_) => StatusCode::BAD_REQUEST,
                TaskPlanError::ModelUnavailable | TaskPlanError::InvalidAnswer(_) => {
                    StatusCode::BAD_GATEWAY
                }
            };
            return (status, plan.to_string()).into_response();
        }
        if let Some(job) = error.downcast_ref::<DraftJobError>() {
            let status = match job {
                DraftJobError::NotFound => StatusCode::NOT_FOUND,
                DraftJobError::TooMany => StatusCode::CONFLICT,
            };
            return (status, job.to_string()).into_response();
        }
        if let Some(code) = error.downcast_ref::<CodeCheckError>() {
            let status = match code {
                CodeCheckError::DoesNotCheck { .. } => StatusCode::BAD_REQUEST,
                CodeCheckError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            };
            return (status, code.to_string()).into_response();
        }
        if let Some(input) = error.downcast_ref::<TemplateInputError>() {
            return (StatusCode::BAD_REQUEST, input.to_string()).into_response();
        }
        if let Some(validation) = error.downcast_ref::<TargetValidationError>() {
            let status = match validation {
                TargetValidationError::InvalidTask
                | TargetValidationError::InvalidProgram(_)
                | TargetValidationError::SessionsUnavailable
                | TargetValidationError::UnusableItems(_)
                | TargetValidationError::ItemsUnavailable => StatusCode::BAD_REQUEST,
                TargetValidationError::ExplicitAgentRequired
                | TargetValidationError::ExplicitAppsRequired
                | TargetValidationError::ExplicitStepsRequired
                | TargetValidationError::ExplicitSubRoutinesRequired => StatusCode::CONFLICT,
            };
            return (status, validation.to_string()).into_response();
        }
        if let Some(refusal) = error.downcast_ref::<RoutineAppsError>() {
            return app_refusal::response(refusal);
        }
        if let Some(refusal) =
            error.downcast_ref::<scheduled_action_core::models::RoutineToolsUnavailable>()
        {
            return (StatusCode::UNPROCESSABLE_ENTITY, refusal.to_string()).into_response();
        }
        if let Some(session) = error.downcast_ref::<RoutineSessionError>() {
            let (status, message) = match session {
                RoutineSessionError::Admission(error) => return (*error).into_response(),
                RoutineSessionError::InvalidCommand | RoutineSessionError::ModelMismatch => {
                    (StatusCode::BAD_REQUEST, session.to_string())
                }
                RoutineSessionError::PersonaUnavailable => {
                    (StatusCode::NOT_FOUND, session.to_string())
                }
                RoutineSessionError::Forbidden => (StatusCode::FORBIDDEN, session.to_string()),
                RoutineSessionError::AppNotConnected | RoutineSessionError::AppsUnsupported => {
                    (StatusCode::UNPROCESSABLE_ENTITY, session.to_string())
                }
                RoutineSessionError::Conflict | RoutineSessionError::TeamAgentComputer => {
                    (StatusCode::CONFLICT, session.to_string())
                }
                RoutineSessionError::RuntimeUnavailable | RoutineSessionError::OperationFailed => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "agent service is unavailable".to_owned(),
                ),
                RoutineSessionError::PromptDeliveryUnknown
                | RoutineSessionError::SponsoredQueueRefused => {
                    (StatusCode::SERVICE_UNAVAILABLE, session.to_string())
                }
                RoutineSessionError::SessionMismatch => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal server error".to_owned(),
                ),
            };
            return (status, message).into_response();
        }
        if let Some(already_running) = error.downcast_ref::<AlreadyRunningError>() {
            tracing::info!(error=%already_running, "scheduled action already running");
            return (StatusCode::CONFLICT, already_running.to_string()).into_response();
        }
        if let Some(owner_not_user) = error.downcast_ref::<OwnerNotUserError>() {
            tracing::warn!(error=%owner_not_user, "scheduled action owner is not a user");
            return (StatusCode::BAD_REQUEST, owner_not_user.to_string()).into_response();
        }
        tracing::error!(error=?error, "scheduled action api error");
        (StatusCode::INTERNAL_SERVER_ERROR, "internal server error").into_response()
    }
}
