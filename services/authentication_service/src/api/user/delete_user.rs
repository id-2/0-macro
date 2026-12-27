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

use rox_user_id::user_id::RoxUserIdStr;

use crate::api::{
    context::{ApiContext, AuthorizationService},
    jwt_session::JwtSessionContext,
    utils::{create_access_token_cookie, create_refresh_token_cookie},
};
use crate::service::account_lifecycle::{account_access_by_profile, close_account};
use crate::service::inference_keys::{InferenceKeyService, OmniRouteCoreClient};
use crate::service::user::delete_user::stop_closed_account_work;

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
            tracing::error!(error=?e, "unable to get user id by email");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?;

    // Profiles whose scheduled actions and agent sessions stop with the account.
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

    // Resolve the lifecycle account from the profile link and record the closure.
    // The profile id is the full `macro|<email>` id, matching `account_user_links`.
    let account_id = account_access_by_profile(&ctx.db, user_id)
        .await
        .map_err(|e| {
<<<<<<< HEAD
            tracing::error!(error=?e, user_id, "unable to resolve account during self-delete");
||||||| 969dd62ca1
            tracing::error!(error=?e, user_id, fusion_auth_user_id, email, "unable to delete user");
=======
            tracing::error!(error=?e, fusion_auth_user_id, "unable to delete user");
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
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
    // A closed account can't sign in to retry, so once this starts it finishes
    // even if the person disconnects.
    tokio::spawn(close_and_stop(ctx.clone(), account_id, users).in_current_span())
        .await
        .map_err(|error| {
            tracing::error!(error=?error, account_id = %account_id, "account closure stopped early");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "unable to close account".to_owned(),
            )
                .into_response()
        })??;

    Ok((StatusCode::OK, Json(GenericSuccessResponse::default())).into_response())
}

/// Closes the account, revokes its inference keys, then stops its work. Keys go
/// first because stopping work can take minutes.
async fn close_and_stop(
    ctx: ApiContext,
    account_id: Uuid,
    users: Vec<RoxUserIdStr<'static>>,
) -> Result<(), Response> {
    let closed = close_account(&ctx.db, account_id, "self_delete", Some(account_id))
        .await
        .map_err(|e| {
            tracing::error!(error=?e, account_id = %account_id, "unable to close account during self-delete");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?;
    tracing::info!(
        account_id = %account_id,
        generation = closed.access_generation,
        already_closed = closed.already_closed,
        "account closed by self-delete"
    );

    let revoked = revoke_inference_keys(account_id).await;
    stop_closed_account_work(ctx.user_deletion.as_ref(), &closed, &users).await;
    revoked
}

/// Revokes every personal inference key in OmniRoute Core. Core's per-key
/// response is the confirmation, so success is returned only after this step is
/// recorded. When Core is not configured there are no keys to revoke.
async fn revoke_inference_keys(account_id: Uuid) -> Result<(), Response> {
    let failed = || {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "unable to revoke inference keys".to_owned(),
        )
            .into_response()
    };
    match OmniRouteCoreClient::from_env() {
        Ok(Some(client)) => InferenceKeyService::new(client)
            .revoke_all_for_account(account_id)
            .await
            .map(|_| ())
            .map_err(|e| {
                tracing::error!(error=?e, account_id = %account_id, "unable to revoke inference keys during self-delete");
                failed()
            }),
        Ok(None) => {
            tracing::warn!(
                account_id = %account_id,
                "OmniRoute Core is not configured; no inference keys to revoke during self-delete"
            );
            Ok(())
        }
        Err(e) => {
            tracing::error!(error=?e, account_id = %account_id, "unable to build OmniRoute Core client during self-delete");
            Err(failed())
        }
    }
}
