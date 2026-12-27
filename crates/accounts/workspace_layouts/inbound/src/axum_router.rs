//! Axum router for the workspace layout endpoints.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, patch},
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    AccountHolderOrInternal, RoxAuthorizationExtractor, RoxAuthorizationState,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use workspace_layouts_core::{
    models::{WorkspaceLayout, WorkspaceLayoutError, WorkspaceLayoutPatch},
    ports::WorkspaceLayoutsService,
};

/// Router state for the workspace layout endpoints.
pub struct WorkspaceLayoutsRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for WorkspaceLayoutsRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S: WorkspaceLayoutsService, Auth> WorkspaceLayoutsRouterState<S, Auth> {
    /// Create router state from a shared service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, Auth> FromRef<WorkspaceLayoutsRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &WorkspaceLayoutsRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the workspace layouts router.
///
/// Routes:
/// - `GET /workspace-layouts`: the caller's layouts.
/// - `POST /workspace-layouts`: save a layout under a new name.
/// - `PATCH /workspace-layouts/{id}`: rename a layout or replace its tabs.
/// - `DELETE /workspace-layouts/{id}`: delete a layout.
pub fn workspace_layouts_router<S, Auth, T>(
    state: WorkspaceLayoutsRouterState<S, Auth>,
) -> Router<T>
where
    S: WorkspaceLayoutsService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/workspace-layouts",
            get(list_workspace_layouts_handler::<S, Auth>)
                .post(create_workspace_layout_handler::<S, Auth>),
        )
        .route(
            "/workspace-layouts/{id}",
            patch(update_workspace_layout_handler::<S, Auth>)
                .delete(delete_workspace_layout_handler::<S, Auth>),
        )
        .with_state(state)
}

/// The caller's saved layouts.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayoutsList {
    /// The layouts, oldest first.
    pub layouts: Vec<WorkspaceLayout>,
}

/// Path params naming a layout.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Path)]
pub struct WorkspaceLayoutParams {
    /// The layout's id.
    pub id: Uuid,
}

/// List the caller's saved workspace layouts.
#[utoipa::path(
    get,
    tag = "user",
    operation_id = "list_workspace_layouts",
    path = "/user/workspace-layouts",
    responses(
        (status = 200, body = WorkspaceLayoutsList),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_workspace_layouts_handler<S, Auth>(
    State(state): State<WorkspaceLayoutsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
) -> Result<Json<WorkspaceLayoutsList>, WorkspaceLayoutsApiError>
where
    S: WorkspaceLayoutsService,
    Auth: RoxAuthorizationService,
{
    let layouts = state
        .service
        .list(&user.authorization.user.rox_user_id)
        .await?;

    Ok(Json(WorkspaceLayoutsList { layouts }))
}

/// Save a workspace layout under a new name. The client picks the id, so a
/// retried request stores one layout.
#[utoipa::path(
    post,
    tag = "user",
    operation_id = "create_workspace_layout",
    path = "/user/workspace-layouts",
    request_body = WorkspaceLayout,
    responses(
        (status = 201, body = WorkspaceLayout),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "The name is taken or the limit is reached"),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn create_workspace_layout_handler<S, Auth>(
    State(state): State<WorkspaceLayoutsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<WorkspaceLayout>,
) -> Result<(StatusCode, Json<WorkspaceLayout>), WorkspaceLayoutsApiError>
where
    S: WorkspaceLayoutsService,
    Auth: RoxAuthorizationService,
{
    let layout = state
        .service
        .create(&user.authorization.user.rox_user_id, body)
        .await?;

    Ok((StatusCode::CREATED, Json(layout)))
}

/// Rename one of the caller's workspace layouts, replace its tabs, or both.
#[utoipa::path(
    patch,
    tag = "user",
    operation_id = "update_workspace_layout",
    path = "/user/workspace-layouts/{id}",
    params(WorkspaceLayoutParams),
    request_body = WorkspaceLayoutPatch,
    responses(
        (status = 200, body = WorkspaceLayout),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "The name is taken"),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn update_workspace_layout_handler<S, Auth>(
    State(state): State<WorkspaceLayoutsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Path(params): Path<WorkspaceLayoutParams>,
    Json(body): Json<WorkspaceLayoutPatch>,
) -> Result<Json<WorkspaceLayout>, WorkspaceLayoutsApiError>
where
    S: WorkspaceLayoutsService,
    Auth: RoxAuthorizationService,
{
    let layout = state
        .service
        .update(&user.authorization.user.rox_user_id, params.id, body)
        .await?;

    Ok(Json(layout))
}

/// Delete one of the caller's workspace layouts. One that is already gone
/// succeeds.
#[utoipa::path(
    delete,
    tag = "user",
    operation_id = "delete_workspace_layout",
    path = "/user/workspace-layouts/{id}",
    params(WorkspaceLayoutParams),
    responses(
        (status = 204, description = "Layout deleted"),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_workspace_layout_handler<S, Auth>(
    State(state): State<WorkspaceLayoutsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Path(params): Path<WorkspaceLayoutParams>,
) -> Result<StatusCode, WorkspaceLayoutsApiError>
where
    S: WorkspaceLayoutsService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .delete(&user.authorization.user.rox_user_id, params.id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// HTTP response mapping for workspace layout use-case errors.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct WorkspaceLayoutsApiError(#[from] WorkspaceLayoutError);

impl IntoResponse for WorkspaceLayoutsApiError {
    fn into_response(self) -> axum::response::Response {
        let Self(error) = self;
        let (status_code, message) = match &error {
            WorkspaceLayoutError::InvalidName | WorkspaceLayoutError::InvalidState(_) => {
                (StatusCode::BAD_REQUEST, error.to_string())
            }
            WorkspaceLayoutError::NotFound => (StatusCode::NOT_FOUND, error.to_string()),
            WorkspaceLayoutError::NameTaken | WorkspaceLayoutError::LimitReached => {
                (StatusCode::CONFLICT, error.to_string())
            }
            WorkspaceLayoutError::Internal(_) => {
                tracing::error!(error=?error, "workspace layouts internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal server error".to_string(),
                )
            }
        };

        (
            status_code,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}
