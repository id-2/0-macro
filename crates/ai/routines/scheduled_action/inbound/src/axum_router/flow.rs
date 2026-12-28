//! Authorize through the same entity receipts as the routine editor.
use super::*;
use scheduled_action_core::flow::{FlowBinding, FlowConflict, FlowLayoutUpdate, FlowOrder};

#[cfg(test)]
mod test;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FlowQuery {
    revision: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/flow",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action_flow",
    params(
        ("id" = String, Path, description = "Scheduled action ID"),
        ("revision" = Option<i64>, Query, description = "Exact program revision. Defaults to current.")
    ),
    responses(
        (status = 200, body = FlowBinding),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 404, body = String, description = "Unknown routine or no map for this revision")
    )
)]
pub(crate) async fn get_flow<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<ViewAccessLevel, Svc, Auth>,
    Query(query): Query<FlowQuery>,
) -> Result<Json<FlowBinding>, ScheduledActionApiError>
where
    S: ScheduledActionService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let map = state
        .service
        .get_flow(&entity_access_receipt, query.revision)
        .await?;
    Ok(Json(map))
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}/flow",
    tag = "scheduled actions",
    operation_id = "set_scheduled_action_flow_layout",
    params(("id" = String, Path, description = "Scheduled action ID")),
    request_body = FlowLayoutUpdate,
    responses(
        (status = 200, body = FlowBinding),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 409, body = FlowConflict)
    )
)]
pub(crate) async fn set_flow_layout<S, Svc, Auth>(
    State(state): State<ScheduledActionRouterState<S, Svc, Auth>>,
    ScheduledActionAccessExtractor {
        entity_access_receipt,
        ..
    }: ScheduledActionAccessExtractor<EditAccessLevel, Svc, Auth>,
    body: Result<Json<FlowLayoutUpdate>, JsonRejection>,
) -> Result<Json<FlowBinding>, ScheduledActionApiError>
where
    S: ScheduledActionService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(update) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let map = state
        .service
        .set_flow_layout(&entity_access_receipt, update)
        .await?;
    Ok(Json(map))
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/{id}/flow/program",
    tag = "scheduled actions",
    operation_id = "reorder_scheduled_action_flow",
    params(("id" = String, Path, description = "Scheduled action ID")),
    request_body = FlowOrder,
    responses(
        (status = 200, body = ScheduledActionResponse),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 404, body = String),
        (status = 409, body = FlowConflict, description = "Stale versions. An active execution returns a plain text conflict.")
    )
)]
pub(crate) async fn reorder_flow<S, Svc, Auth>(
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
    body: Result<Json<FlowOrder>, JsonRejection>,
) -> Result<Json<ScheduledActionResponse>, ScheduledActionApiError>
where
    S: ScheduledActionService + Send + Sync + 'static,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let Json(order) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let updated = state
        .service
        .reorder_flow(
            entity_access_receipt,
            order,
            caller(user.as_ref().ok().map(|user| &user.authorization), &headers),
        )
        .await?;
    Ok(Json(updated.into()))
}
