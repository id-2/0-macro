use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tower_cookies::Cookies;
use {
    rox_authorization_inbound::AccountHolderOrInternal,
    rox_authorization_inbound::RoxAuthorizationExtractor,
};

use rox_user_id::user_id::RoxUserIdStr;

use crate::api::{
    context::{ApiContext, AuthorizationService},
    jwt_session::JwtSessionContext,
    utils::{create_access_token_cookie, create_refresh_token_cookie},
};
use crate::service::account_lifecycle::{account_access_by_profile, close_account};
use crate::service::inference_keys::{InferenceKeyService, OmniRouteCoreClient};
use crate::service::user::delete_user::UserDeletionGateway;

use shared_types::response::{ErrorResponse, GenericSuccessResponse};

/// Closes the caller's account: records the closure in PostgreSQL (status
/// `closed` + access generation bump), revokes personal inference keys in
/// OmniRoute Core, and stops scheduled actions and sessions through the
/// existing deletion gateway. Cookies are cleared and the FusionAuth session
/// is logged out.
///
/// Neither the FusionAuth user nor the profile/account rows are deleted here:
/// deletion is deferred to erasure at/after the 30-day restore deadline.
/// Success is returned only after closure and key revocation are recorded.
#[utoipa::path(
        delete,
        path = "/user/me",
        operation_id = "delete_user",
        responses(
            (status = 200, body=GenericSuccessResponse),
            (status = 401, body=ErrorResponse),
            (status = 500, body=ErrorResponse),
        )
    )]
#[tracing::instrument(skip(ctx, authorization, jwt_session, cookies), fields(user_id=%authorization.authorization.user.user_context.user_id))]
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
    // Perform a logout for the user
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

    let email = user_id.replace("macro|", "");

    // Look up the FusionAuth id for teardown; the FusionAuth user itself is
    // NOT deleted here (deletion is deferred to erasure time).
    let fusion_auth_user_id = ctx
        .auth_client
        .get_user_id_by_email(&email)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, email, "unable to get user id by email");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?;

    // Stop scheduled actions and live agent sessions through the existing
    // deletion gateway where feasible. Best-effort: an unreachable harness
    // must not block the closure itself.
    let users: Vec<RoxUserIdStr<'static>> = match rox_db_client::user::get::get_user_profiles_by_fusionauth_user_id(
        &ctx.db,
        &fusion_auth_user_id,
    )
    .await
    {
        Ok(profiles) => profiles
            .into_iter()
            .filter_map(|profile| match RoxUserIdStr::try_from(profile.clone()) {
                Ok(user) => Some(user),
                Err(error) => {
                    tracing::warn!(error=?error, profile, "skipping unparsable profile id during self-delete");
                    None
                }
            })
            .collect(),
        Err(error) => {
            tracing::warn!(error=?error, "unable to list profiles during self-delete; skipping session teardown");
            Vec::new()
        }
    };
    for user in &users {
        if let Err(error) = ctx
            .user_deletion
            .as_ref()
            .delete_scheduled_actions(user)
            .await
        {
            tracing::warn!(error=?error, %user, "unable to stop scheduled actions during self-delete");
        }
        if let Err(error) = ctx.user_deletion.as_ref().delete_agent_sessions(user).await {
            tracing::warn!(error=?error, %user, "unable to stop agent sessions during self-delete");
        }
    }

    // Resolve the lifecycle account from the profile link and record the closure.
    // The profile id is the full `macro|<email>` id, matching `account_user_links`.
    let account_id = account_access_by_profile(&ctx.db, user_id)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, user_id, "unable to resolve account during self-delete");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?
        .map(|access| access.account_id)
        .ok_or_else(|| {
            tracing::error!(user_id, "no lifecycle account for self-delete");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to resolve account for self-delete".to_owned(),
            )
                .into_response()
        })?;
    let closed = close_account(&ctx.db, account_id, "self_delete", Some(account_id))
        .await
        .map_err(|e| {
            tracing::error!(error=?e, user_id, "unable to close account during self-delete");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?;
    tracing::info!(
        account_id = %account_id,
        generation = closed.access_generation,
        already_closed = closed.already_closed,
        "account closed by self-delete"
    );

    // Revoke every personal inference key in OmniRoute Core. Core's per-key
    // response is the confirmation and revocation is irreversible, so success
    // is returned only after this step is recorded. When Core is not
    // configured there are no keys to revoke.
    match OmniRouteCoreClient::from_env() {
        Ok(Some(client)) => {
            if let Err(e) = InferenceKeyService::new(client)
                .revoke_all_for_account(account_id)
                .await
            {
                tracing::error!(error=?e, account_id = %account_id, "unable to revoke inference keys during self-delete");
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "unable to revoke inference keys".to_owned(),
                )
                    .into_response());
            }
        }
        Ok(None) => {
            tracing::warn!(
                account_id = %account_id,
                "OmniRoute Core is not configured; no inference keys to revoke during self-delete"
            );
        }
        Err(e) => {
            tracing::error!(error=?e, account_id = %account_id, "unable to build OmniRoute Core client during self-delete");
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to revoke inference keys".to_owned(),
            )
                .into_response());
        }
    }

    Ok((StatusCode::OK, Json(GenericSuccessResponse::default())).into_response())
}
