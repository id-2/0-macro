//! Axum route for `POST /kb/v1/capture`: fetch an external source and store it as KB records.

#[cfg(test)]
mod test;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};

use kb_core::capture::{
    CaptureKbSourceCommand, CaptureKbSourceResult, KbCaptureFailure, KbCaptureService,
    KbRecordWriter, KbSourceFetcher,
};

use crate::axum_router::KbHttpError;

/// Maximum HTTP body for a capture request (a Telegram export is sent inline).
const MAX_KB_CAPTURE_HTTP_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Router state for `POST /kb/v1/capture`.
pub struct KbCaptureRouterState<S, F, Auth> {
    service: Arc<KbCaptureService<S, F>>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, F, Auth> Clone for KbCaptureRouterState<S, F, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, F, Auth> KbCaptureRouterState<S, F, Auth> {
    /// Construct the state from a capture service and authorization state.
    pub fn new(
        service: Arc<KbCaptureService<S, F>>,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, F, Auth> FromRef<KbCaptureRouterState<S, F, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &KbCaptureRouterState<S, F, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// HTTP mapping for [`KbCaptureFailure`].
#[derive(Debug)]
pub struct KbCaptureHttpError(KbCaptureFailure);

impl std::fmt::Display for KbCaptureHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl From<KbCaptureFailure> for KbCaptureHttpError {
    fn from(value: KbCaptureFailure) -> Self {
        Self(value)
    }
}

impl IntoResponse for KbCaptureHttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self.0 {
            KbCaptureFailure::Kb(err) => return KbHttpError::Domain(err).into_response(),
            KbCaptureFailure::InvalidRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            KbCaptureFailure::BlockedTarget(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg),
            KbCaptureFailure::Upstream(msg) => {
                tracing::warn!(error = %msg, "kb capture upstream failure");
                (StatusCode::BAD_GATEWAY, msg)
            }
        };
        (
            status,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}

/// Build the router serving `POST /capture` (nested under `/kb/v1`).
pub fn kb_capture_router<S, F, Auth, T>(state: KbCaptureRouterState<S, F, Auth>) -> Router<T>
where
    S: KbRecordWriter,
    F: KbSourceFetcher,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/capture",
            post(capture_source_handler::<S, F, Auth>)
                .layer(DefaultBodyLimit::max(MAX_KB_CAPTURE_HTTP_BODY_BYTES)),
        )
        .with_state(state)
}

/// Fetch a web page, feed, X post, YouTube video, arXiv paper, Reddit thread, or inline
/// Telegram export and store every unique item as a Markdown Knowledge Base record.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_capture_source",
    path = "/kb/v1/capture",
    request_body = CaptureKbSourceCommand,
    responses(
        (status = 200, body = CaptureKbSourceResult),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 422, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 502, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn capture_source_handler<S, F, Auth>(
    State(state): State<KbCaptureRouterState<S, F, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CaptureKbSourceCommand>,
) -> Result<Json<CaptureKbSourceResult>, KbCaptureHttpError>
where
    S: KbRecordWriter,
    F: KbSourceFetcher,
    Auth: RoxAuthorizationService,
{
    let result = state
        .service
        .capture(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(result))
}
