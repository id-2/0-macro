use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use shared_types::response::{EmptyResponse, ErrorResponse};
use {
    rox_authorization_inbound::RoxAuthorizationExtractor, rox_authorization_inbound::UserOrInternal,
};

use crate::api::context::{ApiContext, AuthorizationService};

/// Unmutes all notifications.
/// Existing notifications that were muted manually will remain muted.
#[utoipa::path(
        delete,
        operation_id = "remove_unsubscribe_all",
        path = "/unsubscribe/mute",
        responses(
            (status = 200, body=EmptyResponse),
            (status = 401, body=ErrorResponse),
            (status = 500, body=ErrorResponse),
        )
    )]
#[tracing::instrument(skip(ctx, user))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    user: RoxAuthorizationExtractor<AuthorizationService, UserOrInternal>,
) -> Result<Response, Response> {
    ctx.opt_out
        .unmute_all(user.authorization.user.rox_user_id)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "unable to remove mute all notifications");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    message: "unable to remove mute all notifications".into(),
                }),
            )
                .into_response()
        })?;

    Ok((StatusCode::OK, Json(EmptyResponse {})).into_response())
}
