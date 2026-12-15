#[cfg(test)]
mod test;

use crate::{
    api::context::{ApiContext, AuthorizationService},
    service::account_lifecycle::account_access_by_profile,
};
use axum::{
    Json,
    extract::{self, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rox_db_client::user::get::JwtUserInfo;
use shared_types::authentication::webhooks::populate_jwt::{
    PopulateJwtWebhook, PopulateJwtWebhookResponse,
};
use sqlx::PgPool;
use {
    rox_authorization_inbound::InternalOnly,
    rox_authorization_inbound::RoxAuthorizationExtractor,
};

async fn populate_jwt_for_email(
    db: &PgPool,
    email: &str,
) -> anyhow::Result<PopulateJwtWebhookResponse> {
    let JwtUserInfo {
        id: user_id,
        organization_id,
        email: _,
        rox_user_id,
        signup_confirmed,
    } = rox_db_client::user::get::get_jwt_user_info_by_email(db, email).await?;

    // Belt-and-suspenders confirmation when `user.create.complete` was dropped
    // or not yet subscribed: minting a JWT proves FusionAuth holds this user,
    // so fail the JWT populate rather than minting claims while leaving
    // `signup_confirmed = false`. A zero-row update (Ok(false)) means another
    // request confirmed it first and succeeds cleanly.
    if !signup_confirmed {
        rox_db_client::rox_user::confirm_rox_user_signup(db, &rox_user_id.to_string())
            .await
            .inspect_err(|e| {
                tracing::error!(
                    rox_user_id = %rox_user_id,
                    error = ?e,
                    "unable to confirm macro user signup during JWT populate"
                );
            })?;
    }

    // The profile id doubles as the account link key (`token.rox_user_id`).
    // A lookup failure fails open: the minted token carries no claim and
    // counts as generation 0, and the account check on protected requests
    // still applies once the database is reachable again.
    let access_generation = match account_access_by_profile(db, &user_id).await {
        Ok(account) => account.map(|account| account.access_generation),
        Err(error) => {
            tracing::warn!(?error, "account access lookup failed during JWT populate");
            None
        }
    };

    Ok(PopulateJwtWebhookResponse {
        user_id,
        organization_id,
        root_rox_id: Some(rox_user_id),
        access_generation,
    })
}

/// Populate user jwt webhook
#[tracing::instrument(skip(ctx, req, _internal_authorization))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    _internal_authorization: RoxAuthorizationExtractor<AuthorizationService, InternalOnly>,
    extract::Json(req): extract::Json<PopulateJwtWebhook>,
) -> Result<Response, Response> {
    let email = req.email.to_lowercase();

    tracing::trace!(email, "populating user");

    let response = populate_jwt_for_email(&ctx.db, &email).await.map_err(|e| {
        tracing::error!(email, "failed to get user info");
        (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    })?;

    Ok((StatusCode::OK, Json(response)).into_response())
}
