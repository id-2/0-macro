use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use macro_authorization::{MacroAuthorizationExtractor, UserOrInternal};
use macro_db_client::user::claim_handle::{ClaimHandleError, claim_handle};
use macro_user_id::handle::MailboxHandle;

use crate::api::{
    context::{ApiContext, AuthorizationService},
    registration::handles::{HandleErrorResponse, handle_error_response},
};

/// An authenticated request to claim the account's first-party mailbox handle.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
pub struct ClaimHandleRequest {
    /// A handle satisfying the shared Rox mailbox grammar (normalized to lowercase).
    pub handle: String,
}

/// The claimed handle and its first-party address.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ClaimHandleResponse {
    /// The canonical lowercase handle.
    pub handle: String,
    /// `handle@rox.one`.
    pub address: String,
}

/// Claims a handle once for this account in the unified handle registry.
/// Existing usernames are unchanged until this endpoint is called; a taken
/// handle is never replaced with a suffix.
#[utoipa::path(
    put,
    path = "/user/handle",
    operation_id = "claim_handle",
    request_body = ClaimHandleRequest,
    responses(
        (status = 200, body = ClaimHandleResponse),
        (status = 400, body = HandleErrorResponse),
        (status = 401, body = HandleErrorResponse),
        (status = 409, body = HandleErrorResponse),
        (status = 500, body = HandleErrorResponse),
    )
)]
#[tracing::instrument(skip(ctx, authorization))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    authorization: MacroAuthorizationExtractor<AuthorizationService, UserOrInternal>,
    Json(request): Json<ClaimHandleRequest>,
) -> Result<Response, Response> {
    let handle = MailboxHandle::parse_normalized(&request.handle).map_err(|_| {
        handle_error_response(
            StatusCode::BAD_REQUEST,
            "handle_invalid_or_reserved",
            "invalid or reserved handle",
        )
    })?;
    claim_handle(
        &ctx.db,
        &authorization.authorization.user.user_context.fusion_user_id,
        &handle,
    )
    .await
    .map_err(|error| match error {
        ClaimHandleError::InvalidIdentity => handle_error_response(
            StatusCode::BAD_REQUEST,
            "invalid_identity",
            error.to_string(),
        ),
        ClaimHandleError::Taken => {
            handle_error_response(StatusCode::CONFLICT, "handle_taken", error.to_string())
        }
        ClaimHandleError::AlreadyClaimed => handle_error_response(
            StatusCode::CONFLICT,
            "handle_already_claimed",
            error.to_string(),
        ),
        ClaimHandleError::Database(error) => {
            tracing::error!(?error, "unable to claim mailbox handle");
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "handle_error",
                "unable to claim handle",
            )
        }
    })?;

    Ok(Json(ClaimHandleResponse {
        address: handle.email_address(),
        handle: handle.into_string(),
    })
    .into_response())
}
