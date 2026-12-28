use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tower_cookies::Cookies;
use tracing::Instrument;
use uuid::Uuid;
use {
    rox_authorization_inbound::AccountHolderOrInternal,
    rox_authorization_inbound::RoxAuthorizationExtractor,
};

use crate::api::{
    context::{ApiContext, AuthorizationService},
    jwt_session::JwtSessionContext,
    registration::handles::{HandleErrorResponse, handle_error_response},
    utils::{create_access_token_cookie, create_refresh_token_cookie},
};
use crate::outbound::closed_account_keys::CoreKeyRevoker;
use crate::service::account_lifecycle::{
    LastAdmin, LifecycleError, account_access_by_profile, close_account,
};
use crate::service::user::closure_work::finish_closure;

use shared_types::response::{ErrorResponse, GenericSuccessResponse};

/// Closes the caller's account: records the closure in PostgreSQL (status
/// `closed` + access generation bump), then revokes its personal inference keys
/// in OmniRoute Core and ends its scheduled actions and agent sessions. Cookies
/// are cleared and the FusionAuth session is logged out.
///
/// The platform's last administrator is refused with `last_admin` and stays
/// signed in. Once the closure is recorded the call succeeds: work that could
/// not be ended is repeated in the background until it is.
///
/// Neither the FusionAuth user nor the profile/account rows are deleted here:
/// deletion is deferred to erasure at/after the 30-day restore deadline.
#[utoipa::path(
        delete,
        path = "/user/me",
        operation_id = "delete_user",
        responses(
            (status = 200, body=GenericSuccessResponse),
            (status = 401, body=ErrorResponse),
            (status = 409, body=HandleErrorResponse, description = "The account is the platform's last administrator"),
            (status = 500, body=ErrorResponse),
        )
    )]
#[tracing::instrument(skip(ctx, authorization, jwt_session, cookies), fields(fusionauth_user_id = %authorization.authorization.user.user_context.fusion_user_id))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, AccountHolderOrInternal>,
    JwtSessionContext(jwt_session): JwtSessionContext,
    cookies: Cookies,
) -> Result<Response, Response> {
    let user_context = &authorization.authorization.user.user_context;
    let user_id = &*user_context.user_id;
    // This may seem dumb, but if you delete this account it will delete my fusionauth account and
    // we will then be locked out of fusionauth. So this is a way to prevent any accidental fuck
    // ups from occurring.
    if user_context.user_id == "macro|hutch@rox.one" {
        return Err((StatusCode::FORBIDDEN, "you cannot delete hutch").into_response());
    }
    // Resolve the lifecycle account from the profile link and record the closure.
    // The profile id is the full `macro|<email>` id, matching `account_user_links`.
    let account_id = account_access_by_profile(&ctx.db, user_id)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "unable to resolve account during self-delete");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?
        .map(|access| access.account_id)
        .ok_or_else(|| {
            tracing::error!("no lifecycle account for self-delete");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to resolve account for self-delete".to_owned(),
            )
                .into_response()
        })?;
    // A closed account can't sign in to retry, so once this starts it finishes
    // even if the person disconnects.
    tokio::spawn(close_and_finish(ctx.clone(), account_id).in_current_span())
        .await
        .map_err(|error| {
            tracing::error!(error=?error, account_id = %account_id, "account closure stopped early");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to close account".to_owned(),
            )
                .into_response()
        })??;

    // Only a closed account is signed out: a refused one keeps its session.
    // Remove access token cookie
    let mut access_token_cookie = create_access_token_cookie("");
    access_token_cookie.set_expires(Some(time::OffsetDateTime::now_utc()));
    cookies.add(access_token_cookie);

    // Remove refresh token cookie
    let mut refresh_token_cookie = create_refresh_token_cookie("");
    refresh_token_cookie.set_expires(Some(time::OffsetDateTime::now_utc()));
    cookies.add(refresh_token_cookie);

    // Logout of fusionauth when the request used a FusionAuth session.
    if let Some(jwt_context) = jwt_session
        && let Err(e) = ctx.auth_client.logout(&jwt_context.tid).await
    {
        tracing::warn!(error=?e, "error logging out");
    }

    Ok((StatusCode::OK, Json(GenericSuccessResponse::default())).into_response())
}

/// Closes the account, then ends its work.
async fn close_and_finish(ctx: ApiContext, account_id: Uuid) -> Result<(), Response> {
    let closed = close_account(
        &ctx.db,
        &ctx.admin_sources,
        account_id,
        "self_delete",
        Some(account_id),
        LastAdmin::Refuse,
    )
    .await
    .map_err(|error| match error {
        LifecycleError::LastAdmin => {
            tracing::warn!(account_id = %account_id, "refused to close the last administrator's account");
            handle_error_response(StatusCode::CONFLICT, "last_admin", error.to_string())
        }
        error => {
            tracing::error!(error=?error, account_id = %account_id, "unable to close account during self-delete");
            (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    })?;
    tracing::info!(
        account_id = %account_id,
        generation = closed.access_generation,
        already_closed = closed.already_closed,
        "account closed by self-delete"
    );
    // The account is closed whatever comes of this. Its span has any error, and
    // the sweep repeats what is left.
    let _ = finish_closure(
        &ctx.db,
        ctx.user_deletion.as_ref(),
        &CoreKeyRevoker,
        account_id,
        closed.closure.generation,
    )
    .await;
    Ok(())
}
