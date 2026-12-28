//! What the platform owner set for everyone, for the app to apply.

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use sqlx::PgPool;

use crate::service::owner_defaults::{self, GlobalDefaults};

/// `/global-defaults`, for a state that has the database and authorization.
pub fn router<Auth, St>() -> Router<St>
where
    Auth: RoxAuthorizationService,
    St: Clone + Send + Sync + 'static,
    PgPool: FromRef<St>,
    RoxAuthorizationState<Auth>: FromRef<St>,
{
    Router::new().route("/global-defaults", get(get_handler::<Auth>))
}

/// What the platform owner set for everyone.
#[utoipa::path(
    get,
    operation_id = "get_global_defaults",
    path = "/global-defaults",
    responses(
        (status = 200, body = GlobalDefaults),
        (status = 401, description = "Not signed in"),
        (status = 500, description = "The settings couldn't be read"),
    ),
)]
#[tracing::instrument(skip_all)]
pub async fn get_handler<Auth>(
    State(db): State<PgPool>,
    _caller: RoxAuthorizationExtractor<Auth, UserOnly>,
) -> Result<Json<GlobalDefaults>, StatusCode>
where
    Auth: RoxAuthorizationService,
{
    owner_defaults::for_app(&db)
        .await
        .map(Json)
        .map_err(|error| {
            tracing::error!(?error, "the owner's global defaults are unavailable");
            StatusCode::INTERNAL_SERVER_ERROR
        })
}
