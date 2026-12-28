//! Axum router for user API key endpoints.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use chrono::{DateTime, Utc};
use model_error_response::ErrorResponse;
use serde::{Deserialize, Serialize};
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::AccountHolderOrInternal,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_inbound::USER_API_KEY_HEADER, rox_authorization_inbound::is_program_run,
};

use user_api_key_core::{
    models::{
        CreatedUserApiKey, KeyDomainViolation, UserApiKeyError, UserApiKeyId, UserApiKeyInfo,
        validate_app_api_key_not_inference_key,
    },
    ports::UserApiKeyService,
};

/// Router state for user API key endpoints.
pub struct UserApiKeyRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for UserApiKeyRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Auth> UserApiKeyRouterState<S, Auth>
where
    S: UserApiKeyService,
{
    /// Create router state from a shared service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, Auth> FromRef<UserApiKeyRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &UserApiKeyRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

async fn reject_inference_key_in_app_header(request: Request, next: Next) -> Response {
    if let Some(presented) = request
        .headers()
        .get(USER_API_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        && validate_app_api_key_not_inference_key(presented).is_err()
    {
        return UserApiKeyApiError(UserApiKeyError::from(
            KeyDomainViolation::InferenceKeyInAppApiHeader,
        ))
        .into_response();
    }

    next.run(request).await
}

/// Build the user API key router.
///
/// Routes:
/// - `POST /` — mint a key for the caller.
/// - `GET /` — list the caller's keys as id, name, and created_at.
/// - `DELETE /{id}` — delete one of the caller's keys by opaque id.
pub fn user_api_key_router<S, Auth, T>(state: UserApiKeyRouterState<S, Auth>) -> Router<T>
where
    S: UserApiKeyService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route("/", post(create_user_api_key_handler::<S, Auth>))
        .route("/", get(list_user_api_keys_handler::<S, Auth>))
        .route("/{id}", delete(delete_user_api_key_handler::<S, Auth>))
        .layer(middleware::from_fn(reject_inference_key_in_app_header))
        .with_state(state)
}

/// Request body for minting a key.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserApiKeyRequest {
    /// User-facing name for the key.
    pub name: String,
    /// Optional expiration timestamp. Omit or pass `null` for a key that never expires.
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

/// The caller's API keys as id, name, and created_at.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserApiKeysList {
    /// The caller's keys. Never includes the raw secret or hash.
    pub keys: Vec<UserApiKeyInfo>,
}

/// Path params for deleting a key.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Path)]
pub struct DeleteUserApiKeyParams {
    /// Opaque key identifier.
    pub id: UserApiKeyId,
}

/// Why an agent's program may not create an API key: the key is a full
/// credential for the account that would reach the model, without the
/// program's agent claims.
const PROGRAM_KEY_REFUSAL: &str = "An agent's program cannot create an API key: the key would reach you. Tell the user to create one in Rox's settings.";

/// Mint a new API key for the caller.
#[utoipa::path(
    post,
    tag = "user-api-keys",
    operation_id = "create_user_api_key",
    path = "/user-api-keys",
    request_body = CreateUserApiKeyRequest,
    responses(
        (status = 201, body = CreatedUserApiKey),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_user_api_key_handler<S, Auth>(
    State(state): State<UserApiKeyRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    headers: HeaderMap,
    Json(body): Json<CreateUserApiKeyRequest>,
) -> Result<(StatusCode, Json<CreatedUserApiKey>), UserApiKeyApiError>
where
    S: UserApiKeyService,
    Auth: RoxAuthorizationService,
{
    let attribution = user.authorization.user.attribution();
    if is_program_run(attribution, &headers) {
        tracing::warn!(?attribution, "refused an API key from a program");
        return Err(UserApiKeyError::Forbidden(PROGRAM_KEY_REFUSAL).into());
    }
    let created = state
        .service
        .create_key(
            &user.authorization.user.rox_user_id,
            &body.name,
            body.expires_at,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// List the caller's API keys.
#[utoipa::path(
    get,
    tag = "user-api-keys",
    operation_id = "list_user_api_keys",
    path = "/user-api-keys",
    responses(
        (status = 200, body = UserApiKeysList),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_user_api_keys_handler<S, Auth>(
    State(state): State<UserApiKeyRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
) -> Result<Json<UserApiKeysList>, UserApiKeyApiError>
where
    S: UserApiKeyService,
    Auth: RoxAuthorizationService,
{
    let keys = state
        .service
        .list_keys(&user.authorization.user.rox_user_id)
        .await?;
    Ok(Json(UserApiKeysList { keys }))
}

/// Delete one of the caller's API keys.
#[utoipa::path(
    delete,
    tag = "user-api-keys",
    operation_id = "delete_user_api_key",
    path = "/user-api-keys/{id}",
    params(DeleteUserApiKeyParams),
    responses(
        (status = 204, description = "API key deleted"),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_user_api_key_handler<S, Auth>(
    State(state): State<UserApiKeyRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Path(params): Path<DeleteUserApiKeyParams>,
) -> Result<StatusCode, UserApiKeyApiError>
where
    S: UserApiKeyService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .delete_key(&user.authorization.user.rox_user_id, params.id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// HTTP response mapping for user API key use-case errors.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct UserApiKeyApiError(#[from] UserApiKeyError);

impl IntoResponse for UserApiKeyApiError {
    fn into_response(self) -> axum::response::Response {
        let Self(error) = self;
        let status_code = match &error {
            UserApiKeyError::NotFound => StatusCode::NOT_FOUND,
            UserApiKeyError::BadRequest(_) => StatusCode::BAD_REQUEST,
            UserApiKeyError::Forbidden(_) => StatusCode::FORBIDDEN,
            UserApiKeyError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let message = match &error {
            UserApiKeyError::Internal(_) => {
                tracing::error!(error=?error, "user api key internal server error");
                "internal server error".to_string()
            }
            error => error.to_string(),
        };

        (
            status_code,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::CreateUserApiKeyRequest;
    use chrono::DateTime;

    #[test]
    fn create_request_deserializes_optional_expires_at() {
        let omitted: CreateUserApiKeyRequest =
            serde_json::from_str(r#"{"name":"CI"}"#).expect("omitted expiresAt");
        assert_eq!(omitted.name, "CI");
        assert_eq!(omitted.expires_at, None);

        let explicit_null: CreateUserApiKeyRequest =
            serde_json::from_str(r#"{"name":"CI","expiresAt":null}"#).expect("null expiresAt");
        assert_eq!(explicit_null.expires_at, None);

        let with_timestamp: CreateUserApiKeyRequest =
            serde_json::from_str(r#"{"name":"CI","expiresAt":"2027-01-08T00:00:00Z"}"#)
                .expect("timestamp expiresAt");
        assert_eq!(
            with_timestamp.expires_at,
            Some(
                DateTime::parse_from_rfc3339("2027-01-08T00:00:00Z")
                    .unwrap()
                    .to_utc()
            )
        );
    }
}
