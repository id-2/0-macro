use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOrInternal};
use rox_user_id::handle::MailboxHandle;
use uuid::Uuid;

use crate::{
    api::{
        context::{ApiContext, AuthorizationService},
        registration::handles::{HandleErrorResponse, handle_error_response},
    },
    service::activation::{
        ActivationError, AuthenticatedHandleActivationError, activate_or_claim_handle_for_user,
    },
};

/// An authenticated request to claim the account's first-party mailbox handle.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
pub struct ClaimHandleRequest {
    /// A handle satisfying the shared Rox mailbox grammar (normalized to lowercase).
    pub handle: String,
    /// Optional reservation identifier returned by `POST /auth/registration/handles`.
    #[serde(default)]
    pub reservation_id: Option<Uuid>,
}

/// The claimed handle and its first-party address.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ClaimHandleResponse {
    /// The canonical lowercase handle.
    pub handle: String,
    /// `handle@rox.one`.
    pub address: String,
}

fn map_authenticated_handle_error(error: AuthenticatedHandleActivationError) -> Response {
    match error {
        AuthenticatedHandleActivationError::InvalidIdentity => handle_error_response(
            StatusCode::BAD_REQUEST,
            "invalid_identity",
            error.to_string(),
        ),
        AuthenticatedHandleActivationError::Taken => {
            handle_error_response(StatusCode::CONFLICT, "handle_taken", error.to_string())
        }
        AuthenticatedHandleActivationError::AlreadyClaimed => handle_error_response(
            StatusCode::CONFLICT,
            "handle_already_claimed",
            error.to_string(),
        ),
        AuthenticatedHandleActivationError::Activation(
            err @ (ActivationError::AccountSuspended | ActivationError::AccountClosed),
        ) => handle_error_response(StatusCode::FORBIDDEN, err.code(), err.to_string()),
        AuthenticatedHandleActivationError::Activation(error) => {
            tracing::error!(
                ?error,
                "unable to activate account and claim mailbox handle"
            );
            handle_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "handle_error",
                "unable to claim handle",
            )
        }
    }
}

/// Claims a handle once for this account in the unified handle registry and
/// converges pending SSO/OAuth accounts onto the unified transactional
/// activation gate (`complete_registration_in_tx` + resource provisioning).
#[utoipa::path(
    put,
    path = "/user/handle",
    operation_id = "claim_handle",
    request_body = ClaimHandleRequest,
    responses(
        (status = 200, body = ClaimHandleResponse),
        (status = 400, body = HandleErrorResponse),
        (status = 401, body = HandleErrorResponse),
        (status = 403, body = HandleErrorResponse),
        (status = 409, body = HandleErrorResponse),
        (status = 500, body = HandleErrorResponse),
    )
)]
#[tracing::instrument(skip(ctx, authorization))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOrInternal>,
    Json(request): Json<ClaimHandleRequest>,
) -> Result<Response, Response> {
    // An existing owner can replay a pre-rollout claim. Both activation paths
    // check ownership in claim_handle_for_account_in_tx before committing.
    let handle = MailboxHandle::parse_normalized(&request.handle).map_err(|_| {
        handle_error_response(
            StatusCode::BAD_REQUEST,
            "handle_invalid_or_reserved",
            "invalid or reserved handle",
        )
    })?;

    let outcome = activate_or_claim_handle_for_user(
        &ctx.db,
        &authorization.authorization.user.user_context.fusion_user_id,
        &handle,
        request.reservation_id,
    )
    .await
    .map_err(map_authenticated_handle_error)?;

    ctx.spawn_provisioning_tick_for_owner(outcome.completed.account_id);
    if outcome.newly_activated && !outcome.is_agent {
        ctx.spawn_post_activation_human_effects(&outcome.user_profile_id, &outcome.email);
    }

    Ok(Json(ClaimHandleResponse {
        address: outcome.completed.address,
        handle: outcome.completed.handle,
    })
    .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_handle_request_accepts_legacy_and_reservation_payloads() {
        let bare: ClaimHandleRequest =
            serde_json::from_str(r#"{"handle":"solo_user"}"#).expect("parse bare handle");
        assert_eq!(bare.handle, "solo_user");
        assert_eq!(bare.reservation_id, None);

        let reservation = Uuid::now_v7();
        let with_res: ClaimHandleRequest = serde_json::from_str(&format!(
            r#"{{"handle":"solo_user","reservation_id":"{reservation}"}}"#
        ))
        .expect("parse handle with reservation_id");
        assert_eq!(with_res.reservation_id, Some(reservation));
    }

    #[test]
    fn authenticated_handle_errors_map_to_expected_http_statuses() {
        assert_eq!(
            map_authenticated_handle_error(AuthenticatedHandleActivationError::InvalidIdentity)
                .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            map_authenticated_handle_error(AuthenticatedHandleActivationError::Taken).status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            map_authenticated_handle_error(AuthenticatedHandleActivationError::AlreadyClaimed)
                .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            map_authenticated_handle_error(AuthenticatedHandleActivationError::Activation(
                ActivationError::AccountSuspended
            ))
            .status(),
            StatusCode::FORBIDDEN
        );
    }
}
