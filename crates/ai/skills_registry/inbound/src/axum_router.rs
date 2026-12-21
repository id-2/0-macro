//! Axum HTTP router for `/skills/v1` standalone Skills service endpoints.

#[cfg(test)]
mod test;

use std::sync::Arc;

use agent_attribution::context::{SharingRefused, refuse_sharing};
use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use model_error_response::ErrorResponse;
use rox_authorization_core::{models::RoxUserAuthentication, ports::RoxAuthorizationService};
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};
use uuid::Uuid;

use skills_registry_core::{
    models::{
        ActiveSessionSkill, ArchiveRegisteredSkillResponse, CreateRegisteredSkillCommand,
        CreateSkillBindingCommand, DeleteSkillBindingResponse, ListRegisteredSkillsQuery,
        ListRegisteredSkillsResponse, ListSkillBindingsQuery, ListSkillBindingsResponse,
        RegisteredSkillDetail, RegisteredSkillSummary, SessionLoadSkillCommand,
        SessionUnloadSkillCommand, SkillBindingRecord, SkillBindingTargetKind, SkillRegistryError,
        SkillRevisionRecord, SkillScopeKind, SkillSessionAction, SkillSessionJournalEntry,
        SkillSessionState, ToggleRegisteredSkillCommand, ToggleRegisteredSkillResponse,
        UpdateRegisteredSkillCommand,
    },
    ports::SkillsRegistryService,
};

/// Router state for `/skills/v1` endpoints.
pub struct SkillsRegistryRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for SkillsRegistryRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Auth> SkillsRegistryRouterState<S, Auth>
where
    S: SkillsRegistryService,
{
    /// Construct a new router state from the Skills domain service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }

    /// The registry as the caller may use it: without the skills turned off
    /// for the bot its token is signed for, or in full for the user.
    fn service_for(&self, caller: &RoxUserAuthentication) -> Arc<S> {
        match caller.agent_id {
            Some(bot) => Arc::new(self.service.for_bot(bot)),
            None => self.service.clone(),
        }
    }
}

impl<S, Auth> FromRef<SkillsRegistryRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &SkillsRegistryRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// HTTP error adapter mapping [`SkillRegistryError`] and [`SharingRefused`] to JSON error responses.
#[derive(Debug)]
pub enum SkillsRegistryHttpError {
    /// Domain error from the Skills service.
    Domain(SkillRegistryError),
    /// Scoped agent attempted a disallowed team-sharing write.
    SharingRefused(SharingRefused),
}

impl std::fmt::Display for SkillsRegistryHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Domain(err) => std::fmt::Display::fmt(err, f),
            Self::SharingRefused(err) => std::fmt::Display::fmt(err, f),
        }
    }
}

impl From<SkillRegistryError> for SkillsRegistryHttpError {
    fn from(value: SkillRegistryError) -> Self {
        Self::Domain(value)
    }
}

impl From<SharingRefused> for SkillsRegistryHttpError {
    fn from(value: SharingRefused) -> Self {
        Self::SharingRefused(value)
    }
}

impl IntoResponse for SkillsRegistryHttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::SharingRefused(_) => (StatusCode::FORBIDDEN, SharingRefused::MESSAGE.to_string()),
            Self::Domain(err) => match err {
                SkillRegistryError::NotFound => (StatusCode::NOT_FOUND, err.to_string()),
                SkillRegistryError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg),
                SkillRegistryError::BadRequest(msg) => {
                    let status = if msg == SharingRefused::MESSAGE {
                        StatusCode::FORBIDDEN
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (status, msg)
                }
                SkillRegistryError::Conflict(msg) => (StatusCode::CONFLICT, msg),
                SkillRegistryError::Internal(internal) => {
                    tracing::error!(error = ?internal, "skills registry endpoint internal error");
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal skills service error".to_string(),
                    )
                }
            },
        };
        (
            status,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}

/// Build the `/skills/v1` Axum router.
pub fn skills_registry_router<S, Auth, T>(state: SkillsRegistryRouterState<S, Auth>) -> Router<T>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/skills",
            get(list_skills_handler::<S, Auth>).post(create_skill_handler::<S, Auth>),
        )
        .route(
            "/skills/{skill_id}",
            get(get_skill_handler::<S, Auth>)
                .patch(update_skill_handler::<S, Auth>)
                .delete(archive_skill_handler::<S, Auth>),
        )
        .route(
            "/skills/{skill_id}/toggle",
            post(toggle_skill_handler::<S, Auth>),
        )
        .route(
            "/bindings",
            get(list_bindings_handler::<S, Auth>).post(create_binding_handler::<S, Auth>),
        )
        .route(
            "/bindings/{binding_id}",
            delete(delete_binding_handler::<S, Auth>),
        )
        .route(
            "/sessions/{session_id}",
            get(get_session_skills_handler::<S, Auth>),
        )
        .route(
            "/sessions/{session_id}/load",
            post(load_session_skill_handler::<S, Auth>),
        )
        .route(
            "/sessions/{session_id}/unload",
            post(unload_session_skill_handler::<S, Auth>),
        )
        .with_state(state)
}

/// List merged starter, personal, team, and extension skills with effective `enabled` state and active bindings count.
#[utoipa::path(
    get,
    tag = "skills",
    operation_id = "skills_v1_list",
    path = "/skills/v1/skills",
    params(ListRegisteredSkillsQuery),
    responses(
        (status = 200, body = ListRegisteredSkillsResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_skills_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<ListRegisteredSkillsQuery>,
) -> Result<Json<ListRegisteredSkillsResponse>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .list_skills(user.authorization.user.rox_user_id.as_ref(), query)
        .await?;
    Ok(Json(res))
}

/// Create a personal or team skill, or fork a starter/shared skill, persisting revision 1 with verified SHA-256 digest.
#[utoipa::path(
    post,
    tag = "skills",
    operation_id = "skills_v1_create",
    path = "/skills/v1/skills",
    request_body = CreateRegisteredSkillCommand,
    responses(
        (status = 200, body = RegisteredSkillDetail),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateRegisteredSkillCommand>,
) -> Result<Json<RegisteredSkillDetail>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    refuse_sharing(body.scope_kind == Some(SkillScopeKind::Team) || body.owner_team_id.is_some())?;
    let res = state
        .service_for(&user.authorization.user)
        .create_skill(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Fetch full skill detail including latest markdown instructions, immutable revision history, and target bindings.
#[utoipa::path(
    get,
    tag = "skills",
    operation_id = "skills_v1_get",
    path = "/skills/v1/skills/{skill_id}",
    params(
        ("skill_id" = Uuid, Path, description = "Registered skill UUID")
    ),
    responses(
        (status = 200, body = RegisteredSkillDetail),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(skill_id): Path<Uuid>,
) -> Result<Json<RegisteredSkillDetail>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .get_skill(user.authorization.user.rox_user_id.as_ref(), skill_id)
        .await?;
    Ok(Json(res))
}

/// Update skill metadata or publish a new immutable `skill_revisions` entry with verified SHA-256 digest.
#[utoipa::path(
    patch,
    tag = "skills",
    operation_id = "skills_v1_update",
    path = "/skills/v1/skills/{skill_id}",
    params(
        ("skill_id" = Uuid, Path, description = "Registered skill UUID")
    ),
    request_body = UpdateRegisteredSkillCommand,
    responses(
        (status = 200, body = RegisteredSkillDetail),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn update_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(skill_id): Path<Uuid>,
    Json(body): Json<UpdateRegisteredSkillCommand>,
) -> Result<Json<RegisteredSkillDetail>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .update_skill(user.authorization.user.rox_user_id.as_ref(), skill_id, body)
        .await?;
    Ok(Json(res))
}

/// Soft-archive a personal or team skill.
#[utoipa::path(
    delete,
    tag = "skills",
    operation_id = "skills_v1_archive",
    path = "/skills/v1/skills/{skill_id}",
    params(
        ("skill_id" = Uuid, Path, description = "Registered skill UUID")
    ),
    responses(
        (status = 200, body = ArchiveRegisteredSkillResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn archive_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(skill_id): Path<Uuid>,
) -> Result<Json<ArchiveRegisteredSkillResponse>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .archive_skill(user.authorization.user.rox_user_id.as_ref(), skill_id)
        .await?;
    Ok(Json(res))
}

/// Toggle runtime `enabled` state for a skill immediately without restarting active sessions.
#[utoipa::path(
    post,
    tag = "skills",
    operation_id = "skills_v1_toggle",
    path = "/skills/v1/skills/{skill_id}/toggle",
    params(
        ("skill_id" = Uuid, Path, description = "Registered skill UUID")
    ),
    request_body = ToggleRegisteredSkillCommand,
    responses(
        (status = 200, body = ToggleRegisteredSkillResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn toggle_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(skill_id): Path<Uuid>,
    Json(body): Json<ToggleRegisteredSkillCommand>,
) -> Result<Json<ToggleRegisteredSkillResponse>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    refuse_sharing(body.team_id.is_some())?;
    let res = state
        .service_for(&user.authorization.user)
        .toggle_skill(user.authorization.user.rox_user_id.as_ref(), skill_id, body)
        .await?;
    Ok(Json(res))
}

/// List versioned skill bindings filtered by target kind, target ID, or skill ID.
#[utoipa::path(
    get,
    tag = "skills",
    operation_id = "skills_v1_list_bindings",
    path = "/skills/v1/bindings",
    params(ListSkillBindingsQuery),
    responses(
        (status = 200, body = ListSkillBindingsResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_bindings_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<ListSkillBindingsQuery>,
) -> Result<Json<ListSkillBindingsResponse>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .list_bindings(user.authorization.user.rox_user_id.as_ref(), query)
        .await?;
    Ok(Json(res))
}

/// Bind a versioned skill revision with verified SHA-256 digest to a Custom Agent, Routine, Teammate, or Project.
#[utoipa::path(
    post,
    tag = "skills",
    operation_id = "skills_v1_create_binding",
    path = "/skills/v1/bindings",
    request_body = CreateSkillBindingCommand,
    responses(
        (status = 200, body = SkillBindingRecord),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_binding_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateSkillBindingCommand>,
) -> Result<Json<SkillBindingRecord>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .create_binding(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Unbind a versioned skill binding by binding UUID.
#[utoipa::path(
    delete,
    tag = "skills",
    operation_id = "skills_v1_delete_binding",
    path = "/skills/v1/bindings/{binding_id}",
    params(
        ("binding_id" = Uuid, Path, description = "Skill binding UUID")
    ),
    responses(
        (status = 200, body = DeleteSkillBindingResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_binding_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(binding_id): Path<Uuid>,
) -> Result<Json<DeleteSkillBindingResponse>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .delete_binding(user.authorization.user.rox_user_id.as_ref(), binding_id)
        .await?;
    Ok(Json(res))
}

/// Resolve durable loaded and effective active skills for a runtime session.
#[utoipa::path(
    get,
    tag = "skills",
    operation_id = "skills_v1_get_session",
    path = "/skills/v1/sessions/{session_id}",
    params(
        ("session_id" = String, Path, description = "Runtime session identifier")
    ),
    responses(
        (status = 200, body = SkillSessionState),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_session_skills_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(session_id): Path<String>,
) -> Result<Json<SkillSessionState>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .get_session_skills(user.authorization.user.rox_user_id.as_ref(), &session_id)
        .await?;
    Ok(Json(res))
}

/// Durably load a skill revision into a runtime session and return updated effective session state.
#[utoipa::path(
    post,
    tag = "skills",
    operation_id = "skills_v1_load_session_skill",
    path = "/skills/v1/sessions/{session_id}/load",
    params(
        ("session_id" = String, Path, description = "Runtime session identifier")
    ),
    request_body = SessionLoadSkillCommand,
    responses(
        (status = 200, body = SkillSessionState),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn load_session_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(session_id): Path<String>,
    Json(body): Json<SessionLoadSkillCommand>,
) -> Result<Json<SkillSessionState>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .load_session_skill(
            user.authorization.user.rox_user_id.as_ref(),
            &session_id,
            body,
        )
        .await?;
    Ok(Json(res))
}

/// Durably unload a skill from a runtime session and return updated effective session state.
#[utoipa::path(
    post,
    tag = "skills",
    operation_id = "skills_v1_unload_session_skill",
    path = "/skills/v1/sessions/{session_id}/unload",
    params(
        ("session_id" = String, Path, description = "Runtime session identifier")
    ),
    request_body = SessionUnloadSkillCommand,
    responses(
        (status = 200, body = SkillSessionState),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn unload_session_skill_handler<S, Auth>(
    State(state): State<SkillsRegistryRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(session_id): Path<String>,
    Json(body): Json<SessionUnloadSkillCommand>,
) -> Result<Json<SkillSessionState>, SkillsRegistryHttpError>
where
    S: SkillsRegistryService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service_for(&user.authorization.user)
        .unload_session_skill(
            user.authorization.user.rox_user_id.as_ref(),
            &session_id,
            body,
        )
        .await?;
    Ok(Json(res))
}

/// Standalone `/skills/v1` OpenAPI specification merged into `document_storage_service`.
#[derive(utoipa::OpenApi)]
#[openapi(
    paths(
        list_skills_handler,
        create_skill_handler,
        get_skill_handler,
        update_skill_handler,
        archive_skill_handler,
        toggle_skill_handler,
        list_bindings_handler,
        create_binding_handler,
        delete_binding_handler,
        get_session_skills_handler,
        load_session_skill_handler,
        unload_session_skill_handler,
    ),
    components(schemas(
        SkillScopeKind,
        SkillBindingTargetKind,
        SkillSessionAction,
        SkillRevisionRecord,
        SkillBindingRecord,
        RegisteredSkillSummary,
        RegisteredSkillDetail,
        ListRegisteredSkillsQuery,
        ListRegisteredSkillsResponse,
        CreateRegisteredSkillCommand,
        UpdateRegisteredSkillCommand,
        ToggleRegisteredSkillCommand,
        ToggleRegisteredSkillResponse,
        ArchiveRegisteredSkillResponse,
        ListSkillBindingsQuery,
        ListSkillBindingsResponse,
        CreateSkillBindingCommand,
        DeleteSkillBindingResponse,
        SkillSessionJournalEntry,
        ActiveSessionSkill,
        SkillSessionState,
        SessionLoadSkillCommand,
        SessionUnloadSkillCommand,
        ErrorResponse,
    ))
)]
pub struct SkillsRegistryApi;
