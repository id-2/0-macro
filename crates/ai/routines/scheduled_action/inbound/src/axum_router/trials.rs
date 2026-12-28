//! Owner-only, versioned previews. The request never carries a task, a plan,
//! a user id, permissions or an execution mode.

use super::*;
use scheduled_action_core::dry_run::{TrialReceipt, TrialRequest, TrialView};

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
pub struct TrialQuery {
    /// Omit to recover the latest preview after reopening the editor.
    #[param(value_type = Option<String>, format = Uuid)]
    pub run_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StopTrial {
    #[schema(value_type = String, format = Uuid)]
    pub run_id: Uuid,
}

fn require_person(
    user: &UserOrInternalAuthorization,
    headers: &axum::http::HeaderMap,
) -> Result<(), ScheduledActionApiError> {
    if matches!(user.caller, UserOrInternalCaller::User) && is_in_person(&user.user, headers) {
        Ok(())
    } else {
        Err(ScheduledActionApiError::OnlyOwner(
            "Only the owner in the app may use previews.",
        ))
    }
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/trials",
    tag = "scheduled actions",
    operation_id = "start_scheduled_action_trial",
    params(("id" = String, Path, description = "ID of a personal bot's routine")),
    request_body = TrialRequest,
    responses(
        (status = 200, body = TrialReceipt),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 404, body = String),
        (status = 402, body = AiAdmissionErrorBody),
        (status = 409, body = String, description = "Stale revision, conflicting key, blocked or busy"),
        (status = 422, body = RoutineAppsErrorBody),
        (status = 503, body = AiAdmissionErrorBody),
        (status = 500, body = String),
    )
)]
/// Preview one saved revision. A retry with the same key returns the same run.
pub async fn start_trial<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: axum::http::HeaderMap,
    body: Result<Json<TrialRequest>, JsonRejection>,
) -> Result<Json<TrialReceipt>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    require_person(&user.authorization, &headers)?;
    let Json(request) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    Ok(Json(
        state
            .service
            .start_trial(entity_access_receipt, request)
            .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/trials",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action_trial",
    params(("id" = String, Path, description = "ID of a personal bot's routine"), TrialQuery),
    responses(
        (status = 200, body = Option<TrialView>),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
/// Inspect a specific preview, or the latest one (null when absent).
pub async fn get_trial<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: axum::http::HeaderMap,
    Query(query): Query<TrialQuery>,
) -> Result<Json<Option<TrialView>>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    require_person(&user.authorization, &headers)?;
    Ok(Json(
        state
            .service
            .trial(entity_access_receipt, query.run_id)
            .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/{id}/trials/stop",
    tag = "scheduled actions",
    operation_id = "stop_scheduled_action_trial",
    params(("id" = String, Path, description = "ID of a personal bot's routine")),
    request_body = StopTrial,
    responses(
        (status = 204, description = "Stop requested or preview already finished"),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 404, body = String),
        (status = 500, body = String),
    )
)]
/// Request cancellation of this preview. A completed run is left alone.
pub async fn stop_trial<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<OwnerAccessLevel, Svc, Auth>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: axum::http::HeaderMap,
    body: Result<Json<StopTrial>, JsonRejection>,
) -> Result<StatusCode, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    require_person(&user.authorization, &headers)?;
    let Json(request) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    state
        .service
        .stop_trial(entity_access_receipt, request.run_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
